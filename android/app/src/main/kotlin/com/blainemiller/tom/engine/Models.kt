package com.blainemiller.tom.engine

import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.put

class TomException(message: String) : Exception(message)

/** A song as the engine sees it: the blueprint JSON plus what the UI needs to show it. */
data class TomSong(
    /** The blueprint, passed back to the engine to render. */
    val json: String,
    /** "#song:quiet-owl-7&length=short" or "#song=…": the shortest link that rebuilds this exact song. */
    val link: String,
    val title: String,
    val style: String,
    val key: String,
    val mode: String,
    val bpm: Double,
) {
    val id: String get() = link
}

/** The dials of the Melody Machine. Field names match the engine's recipe JSON. */
data class MelodyRecipe(
    val style: String,
    val key: String,
    val mode: String,
    val bpm: Int,
    val bars: Int,
    val density: Double,
    val syncopation: Double,
    val contour: String,
    val form: String,
    val octave: Int,
    val progression: String,
    val chords: Boolean,
    val bass: Boolean,
    val drums: String,
    val sound: String,
    val tag: String,
) {
    fun toJson(): JsonObject = buildJsonObject {
        put("style", style); put("key", key); put("mode", mode); put("bpm", bpm); put("bars", bars)
        put("density", density); put("syncopation", syncopation); put("contour", contour); put("form", form)
        put("octave", octave); put("progression", progression); put("chords", chords); put("bass", bass)
        put("drums", drums); put("sound", sound); put("tag", tag)
    }

    companion object {
        fun fromJson(o: JsonObject): MelodyRecipe? {
            fun str(k: String) = (o[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
            fun num(k: String) = (o[k] as? JsonPrimitive)?.doubleOrNull
            fun flag(k: String) = (o[k] as? JsonPrimitive)?.booleanOrNull
            return MelodyRecipe(
                style = str("style") ?: return null, key = str("key") ?: return null, mode = str("mode") ?: return null,
                bpm = num("bpm")?.toInt() ?: return null, bars = num("bars")?.toInt() ?: return null,
                density = num("density") ?: return null, syncopation = num("syncopation") ?: return null,
                contour = str("contour") ?: return null, form = str("form") ?: return null, octave = num("octave")?.toInt() ?: return null,
                progression = str("progression") ?: "", chords = flag("chords") ?: return null, bass = flag("bass") ?: return null,
                drums = str("drums") ?: return null, sound = str("sound") ?: "", tag = str("tag") ?: return null,
            )
        }
    }
}

data class StyleInfo(val id: String, val name: String, val blurb: String, val key: String, val mode: String, val bpm: Double, val color: String)
data class StationInfo(val id: String, val name: String)
data class Catalog(val styles: List<StyleInfo>, val stations: List<StationInfo>)

/** What a shared link or pasted tag turned out to be. */
sealed interface SharedItem {
    data class Melody(val song: TomSong, val recipe: MelodyRecipe) : SharedItem
    data class Song(val song: TomSong) : SharedItem
    data class Radio(val station: String?) : SharedItem
}

data class NoteEvent(val track: String, val midi: Double?, val drum: String?, val time: Double, val duration: Double, val velocity: Double)

/** A rendered song: interleaved 16-bit stereo audio at [SAMPLE_RATE] and the notes behind it. */
class RenderedSong(val song: TomSong, val pcm: ShortArray, val seconds: Double, val bpm: Double, val notes: List<NoteEvent>) {
    val frames: Int get() = pcm.size / 2
    companion object { const val SAMPLE_RATE = 44100 }
}
