package com.blainemiller.tom

import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import com.blainemiller.tom.data.BlueprintStore
import com.blainemiller.tom.data.Library
import com.blainemiller.tom.data.RadioHistory
import com.blainemiller.tom.data.RecipeStore
import com.blainemiller.tom.engine.Blueprint
import com.blainemiller.tom.engine.BlockInfo
import com.blainemiller.tom.engine.BlockType
import com.blainemiller.tom.engine.MelodyRecipe
import com.blainemiller.tom.engine.RenderedSong
import com.blainemiller.tom.engine.SharedItem
import com.blainemiller.tom.engine.StationInfo
import com.blainemiller.tom.engine.StyleInfo
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.engine.TomSong
import com.blainemiller.tom.extras.Extras
import com.blainemiller.tom.playback.PcmPlayer
import com.blainemiller.tom.playback.Radio
import kotlinx.coroutines.CancellationException
import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File

enum class AppTab { Melody, Composer, Radio, Songs }

/**
 * Everything the screens and the media session share, one per process (see TomApp). Mirrors AppModel.swift.
 * [scope] is the main-thread scope; rendering runs on [worker].
 */
class AppModel(
    val tom: Tom,
    val player: PcmPlayer,
    dataDir: File,
    private val cacheDir: File,
    private val scope: CoroutineScope,
    private val worker: CoroutineDispatcher = Dispatchers.Default,
    newSeed: () -> String = { java.util.UUID.randomUUID().toString() },
) {
    val library = Library(dataDir)
    private val recipes = RecipeStore(dataDir)
    val customMix = com.blainemiller.tom.engine.CustomMixStore(dataDir)
    val styles: List<StyleInfo>
    val stations: List<StationInfo>
    val radio: Radio

    var tab by mutableStateOf(AppTab.Melody)
    /** What the player is playing, so the right screen shows the controls and the mini player knows where to go back to. */
    var source by mutableStateOf(AppTab.Melody)
        private set
    /** Bumped when something wants a tactile tick (a new melody, a station tuned, a song saved). Observed by the UI. */
    var hapticTick by mutableStateOf(0)
        private set

    // Melody Machine
    var recipe by mutableStateOf(MelodyRecipe("pop", "C", "major", 108, 8, 0.5, 0.3, "arch", "AABA", 1, "", true, true, "light", "", "hello-tom"))
        private set
    var melody by mutableStateOf<RenderedSong?>(null)
        private set
    var melodyError by mutableStateOf<String?>(null)
        private set
    var isRenderingMelody by mutableStateOf(false)
        private set

    /** A song opened from a link or built in Songs. */
    var opened by mutableStateOf<RenderedSong?>(null)
        private set
    var isBuilding by mutableStateOf(false)
        private set
    /** An inline message for the Songs screen (a link that could not be read, a song that could not be built). */
    var message by mutableStateOf<String?>(null)
    /** "Radio" / "Melody Machine" / "Songs": the line under the title in the notification and mini player. */
    var subtitle by mutableStateOf("Tom")
        private set

    // Composer
    var blueprint by mutableStateOf<Blueprint?>(null)
        private set
    var composed by mutableStateOf<RenderedSong?>(null)
        private set
    /** The second each block starts, for the playhead on the timeline. */
    var starts by mutableStateOf<List<Double>>(emptyList())
        private set
    var selectedBlock by mutableStateOf<String?>(null)
    var composerError by mutableStateOf<String?>(null)
        private set
    var isComposing by mutableStateOf(false)
        private set
    val blockTypes: List<BlockType>
    /** The song the export sheet is open for, or null. */
    var exporting by mutableStateOf<RenderedSong?>(null)

    /** What this edition adds to the screens, if anything (see the `extras` package of each edition). */
    var extras by mutableStateOf<Extras?>(null)
    /** Called when the Composer's song was written again or cleared. */
    var onComposed: (() -> Unit)? = null

    private val blueprints = BlueprintStore(dataDir)
    private var composeJob: Job? = null
    private var soloPlaying = false

    private var renderJob: Job? = null
    private var buildJob: Job? = null

    init {
        val cat = tom.catalog()
        styles = cat.styles.map { it.copy(color = SafeColor.safeHex(it.color)) }
        stations = cat.stations
        blockTypes = tom.blockTypes()
        radio = Radio(tom, player, RadioHistory(dataDir), scope, worker, newSeed)
        recipe = recipes.load() ?: runCatching { tom.melody(tom.randomTag(newSeed())).second }.getOrDefault(recipe)
        player.onFinish = { scope.launch { songEnded() } }
        player.onAdvance = { song -> scope.launch { if (source == AppTab.Radio) radio.advanced(song) } }
        radio.onTrack = { _, st -> subtitle = st?.let { "${it.name} Radio" } ?: "Tom" }
        configureTransport()
        renderMelody(autoplay = false)
        blueprints.load()?.let { blueprint = it; renderComposer(autoplay = false) }
    }

    // ── Melody Machine ────────────────────────────────────────────────────────────────────────────────

    /** Change dials; the melody is re-rendered shortly after the last change and keeps playing from the same spot. */
    fun edit(change: (MelodyRecipe) -> MelodyRecipe) { recipe = change(recipe); scheduleMelody() }

    fun chooseStyle(id: String) {
        val s = styles.firstOrNull { it.id == id } ?: return
        edit { it.copy(style = id, key = s.key, mode = s.mode, bpm = Math.round(s.bpm).toInt(), progression = "", sound = "") }
    }

    fun newMelody() {
        val (_, r) = runCatching { tom.melody(tom.randomTag()) }.getOrNull() ?: return
        recipe = r
        hapticTick++
        renderMelody(autoplay = true)
    }

    fun setTag(text: String) {
        val t = text.trim()
        if (t.isEmpty()) return
        val (_, r) = try { tom.melody(t) } catch (e: Exception) { melodyError = e.message; return }
        recipe = r
        renderMelody(autoplay = true)
    }

    /** Dials back to what the seed alone gives. */
    fun resetDials() {
        val (_, r) = runCatching { tom.melody(recipe.tag) }.getOrNull() ?: return
        recipe = r
        renderMelody(autoplay = false)
    }

    private fun scheduleMelody() {
        renderJob?.cancel()
        renderJob = scope.launch { delay(140); performMelodyRender(autoplay = false) }
    }

    fun renderMelody(autoplay: Boolean) {
        renderJob?.cancel()
        renderJob = scope.launch { performMelodyRender(autoplay) }
    }

    private suspend fun performMelodyRender(autoplay: Boolean) {
        val r = recipe
        isRenderingMelody = true
        try {
            val rendered = withContext(worker) { tom.render(tom.melody(r)) }
            melodyError = null
            melody = rendered
            recipes.save(r)
            if (autoplay) { source = AppTab.Melody; configureTransport(); subtitle = "Melody Machine"; player.load(rendered) }
            else if (source == AppTab.Melody && player.state.value.song != null) player.replace(rendered)
        } catch (e: CancellationException) {
            throw e
        } catch (e: Exception) {
            melodyError = e.message ?: "Couldn't write this melody."
        } finally { isRenderingMelody = false }
    }

    fun playMelody() {
        val m = melody ?: return
        if (source == AppTab.Melody && player.state.value.song?.song?.link == m.song.link) { player.toggle(); return }
        source = AppTab.Melody; configureTransport(); subtitle = "Melody Machine"; player.load(m)
    }

    // ── Songs and links ───────────────────────────────────────────────────────────────────────────────

    /** Play a link (a melody, a whole song or a station) from anywhere: paste box, URL, history, the system. */
    fun open(link: String, edit: Boolean = false) {
        val text = LinkParser.normalize(link)
        if (text.isEmpty()) return
        try {
            when (val item = tom.decode(text)) {
                is SharedItem.Melody -> { recipe = item.recipe; tab = AppTab.Melody; renderMelody(autoplay = true) }
                is SharedItem.Song -> if (edit) edit(item.song) else { tab = AppTab.Songs; play(item.song) }
                is SharedItem.Radio -> { stations.firstOrNull { it.id == (item.station ?: "mix") }?.let { tab = AppTab.Radio; tune(it) } }
                null -> {
                    // A bare phrase is a tag: it makes a melody.
                    val (_, r) = tom.melody(text)
                    recipe = r; tab = AppTab.Melody; renderMelody(autoplay = true)
                }
            }
            message = null
        } catch (e: Exception) { message = e.message ?: "That link did not open." }
    }

    fun play(song: TomSong) {
        buildJob?.cancel()
        isBuilding = true
        buildJob = scope.launch {
            try {
                val r = withContext(worker) { tom.render(song) }
                opened = r; source = AppTab.Songs; configureTransport(); subtitle = "Songs"; player.load(r)
                message = null
            } catch (e: CancellationException) { throw e } catch (e: Exception) { message = e.message ?: "Couldn't build this song." } finally { isBuilding = false }
        }
    }

    fun build(tag: String, style: String?, length: String) {
        val t = tag.trim()
        try { play(tom.song(t.ifEmpty { tom.randomTag() }, length = length, style = style)); hapticTick++ } catch (e: Exception) { message = e.message }
    }

    fun tune(st: StationInfo) { source = AppTab.Radio; configureTransport(); radio.tune(st); hapticTick++ }

    fun replayFromHistory(link: String) { source = AppTab.Radio; configureTransport(); radio.replay(link) }

    // ── playback plumbing ─────────────────────────────────────────────────────────────────────────────

    /** Next / previous in the lock screen, headset and car: only Radio has them. */
    val canSkip: Boolean get() = source == AppTab.Radio && radio.station.value != null
    fun skipNext() { if (canSkip) radio.next() }
    fun skipPrevious() { if (canSkip) radio.previous() }

    /**
     * Play from the lock screen, a headset or the car. Android Auto sends "play" right after the station or song somebody
     * picked, while it is still being written: that one starts by itself, so nothing else may start in its place.
     */
    fun resume() {
        if (isBuilding || (source == AppTab.Radio && radio.isPreparing.value)) return
        if (player.state.value.song == null) playMelody() else player.play()
    }

    private fun configureTransport() {
        player.nextProvider = when (source) {
            AppTab.Radio -> { { radio.peekNext() } }
            AppTab.Melody -> { { melody } }      // the Melody Machine loops, with no gap
            AppTab.Songs, AppTab.Composer -> null
        }
    }

    private fun songEnded() {
        when (source) {
            AppTab.Melody -> { player.seek(0.0); player.play() }
            AppTab.Radio -> radio.next()
            AppTab.Songs, AppTab.Composer -> Unit
        }
    }

    /** The song on the player right now, for share and save buttons. */
    val current: TomSong? get() = player.state.value.song?.song

    /** A light tick for selecting things. */
    fun hapticPulse() { hapticTick++ }

    fun toggleSaved(song: TomSong) { library.toggle(song); hapticTick++ }

    /** Writes a WAV or MIDI file of [song] into the cache and returns it, for the share sheet. */
    suspend fun export(song: TomSong, midi: Boolean): File? = try {
        withContext(worker) {
            val dir = File(cacheDir, "exports").also { it.mkdirs() }
            dir.listFiles()?.forEach { it.delete() }
            val name = song.title.replace(Regex("[^A-Za-z0-9 _-]"), "").trim().ifEmpty { "Tom" } + if (midi) ".mid" else ".wav"
            File(dir, name).also { it.writeBytes(tom.export(song, midi)) }
        }
    } catch (e: CancellationException) { throw e } catch (e: Exception) { message = "Couldn't prepare the file: ${e.message}"; null }

    // ── Composer ──────────────────────────────────────────────────────────────────────────────────────

    /** Build a brand-new whole song and open it for editing. */
    fun composeNew(style: String? = null, length: String = "full") {
        try {
            blueprint = Blueprint.parse(tom.song(tom.randomTag(), length = length, style = style).json)
            selectedBlock = null; hapticTick++
            renderComposer(autoplay = true)
        } catch (e: Exception) { composerError = e.message }
    }

    /** Open a song from Songs in the Composer. */
    fun edit(song: TomSong) {
        blueprint = Blueprint.parse(song.json); selectedBlock = null; tab = AppTab.Composer
        renderComposer(autoplay = false)
    }

    /** Apply an edit to the blueprint; the song is re-rendered shortly after the last change. */
    fun change(f: (Blueprint) -> Blueprint) {
        val b = blueprint ?: return
        blueprint = f(b).markEdited()
        composeJob?.cancel()
        composeJob = scope.launch { delay(250); performCompose(autoplay = false) }
    }

    fun changeBlock(id: String, f: (BlockInfo) -> BlockInfo) = change { it.update(id, f) }

    fun renderComposer(autoplay: Boolean) {
        composeJob?.cancel()
        composeJob = scope.launch { performCompose(autoplay) }
    }

    private suspend fun performCompose(autoplay: Boolean) {
        val b = blueprint ?: return
        isComposing = true
        try {
            val (r, tl) = withContext(worker) { tom.render(b) to tom.timeline(b) }
            composerError = null; composed = r; starts = tl.starts
            onComposed?.invoke()
            blueprints.save(b)
            if (autoplay) { soloPlaying = false; source = AppTab.Composer; configureTransport(); subtitle = "Composer"; player.load(r) }
            else if (source == AppTab.Composer && player.state.value.song != null && !soloPlaying) { subtitle = "Composer"; player.replace(r) }
        } catch (e: CancellationException) { throw e } catch (e: Exception) { composerError = e.message ?: "Couldn't write this song." } finally { isComposing = false }
    }

    fun playComposer() {
        val c = composed ?: return
        if (source == AppTab.Composer && !soloPlaying && player.state.value.song?.song?.link == c.song.link) { player.toggle(); return }
        soloPlaying = false; source = AppTab.Composer; configureTransport(); subtitle = "Composer"; player.load(c)
    }

    /** The Composer's song (not a single block of it) is what the player has. */
    val composerOnAir: Boolean get() = source == AppTab.Composer && !soloPlaying && composed != null && player.state.value.song?.song?.link == composed?.song?.link

    /**
     * Plays [pcm] as the Composer's song: the same notes, title and link with different audio, so saving and sharing
     * stay about the song itself. Null is the song as written. Keeps its place when that song is already on.
     */
    fun playComposed(pcm: ShortArray?, subtitle: String) {
        val c = composed ?: return
        val r = if (pcm == null) c else RenderedSong(c.song, pcm, c.seconds, c.bpm, c.notes)
        if (composerOnAir) player.replace(r) else { soloPlaying = false; source = AppTab.Composer; configureTransport(); player.load(r) }
        this.subtitle = subtitle
    }

    fun showComposerError(text: String) { composerError = text }

    fun playBlock(id: String) {
        val b = blueprint ?: return
        scope.launch {
            try {
                val r = withContext(worker) { tom.render(b.solo(id)) }
                soloPlaying = true; source = AppTab.Composer; configureTransport(); subtitle = "Composer · one block"; player.load(r)
            } catch (e: CancellationException) { throw e } catch (e: Exception) { composerError = e.message }
        }
    }

    fun surprise(id: String) {
        val b = blueprint ?: return
        val blk = b.blocks.firstOrNull { it.id == id } ?: return
        try {
            val n = tom.autoBlock(b, blk.withLocked(false)).withLocked(blk.locked)
            change { it.update(id) { _ -> n } }; hapticTick++
        } catch (e: Exception) { composerError = e.message }
    }

    fun finishArrangement(reroll: Boolean) {
        val b = blueprint ?: return
        try { blueprint = tom.autoFill(b, reroll); renderComposer(autoplay = false); hapticTick++ } catch (e: Exception) { composerError = e.message }
    }

    fun addBlock(kind: String) {
        try {
            val nb = tom.makeBlock(kind)
            if (blueprint == null) composeNew()
            val after = selectedBlock
            change { it.insert(nb, after) }
            selectedBlock = BlockInfo(nb).id
        } catch (e: Exception) { composerError = e.message }
    }

    fun clearComposer() {
        composeJob?.cancel(); blueprint = null; composed = null; starts = emptyList(); selectedBlock = null; blueprints.save(null)
        onComposed?.invoke()
        if (source == AppTab.Composer) player.stop()
    }
}
