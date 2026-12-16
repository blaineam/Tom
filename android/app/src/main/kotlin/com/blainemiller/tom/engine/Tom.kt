package com.blainemiller.tom.engine

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import java.util.UUID

/**
 * Thin Kotlin face of the Rust core, mirroring `Tom` in the Apple app's Engine.swift. Everything is pure and
 * thread-safe: call it off the main thread (a full song renders in a fraction of a second, but there is no reason
 * to block the UI for it).
 */
class Tom(private val core: CoreBackend) {
    val version: String get() = core.version()

    private fun obj(text: String): JsonObject {
        val o = try { Json.parseToJsonElement(text) as? JsonObject } catch (_: Exception) { null }
            ?: throw TomException("The engine sent something unexpected.")
        (o["error"] as? JsonPrimitive)?.takeIf { it.isString }?.let { throw TomException(it.content) }
        return o
    }

    /** `melodyLink`: a Melody Machine song is shared by its recipe ("#tag&bpm=…"), not as a full blueprint. */
    private fun song(o: JsonObject, melodyLink: Boolean = false): TomSong {
        val link = (if (melodyLink) ((o["recipe"] as? JsonObject)?.get("link") as? JsonPrimitive)?.content else null)
            ?: (o["link"] as? JsonPrimitive)?.content
        val song = o["song"] as? JsonObject
        if (song == null || link == null) throw TomException("The engine sent a song without notes.")
        fun str(k: String) = (song[k] as? JsonPrimitive)?.takeIf { it.isString }?.content ?: ""
        val title = (o["title"] as? JsonPrimitive)?.content?.takeIf { it.isNotEmpty() } ?: str("title").ifEmpty { "Untitled" }
        return TomSong(song.toString(), link, title, str("style"), str("key"), str("mode"), (song["bpm"] as? JsonPrimitive)?.doubleOrNull ?: 0.0)
    }

    private fun recipe(o: JsonElement?): MelodyRecipe =
        (o as? JsonObject)?.let(MelodyRecipe::fromJson) ?: throw TomException("The engine sent a melody without dials.")

    /** A shared link (a full URL, a `#hash` or a bare tag-link) or null when it is not one of ours. */
    fun decode(input: String): SharedItem? {
        val o = obj(core.decodeShare(input))
        return when ((o["kind"] as? JsonPrimitive)?.content) {
            "song" -> SharedItem.Song(song(o))
            "melody" -> SharedItem.Melody(song(o, melodyLink = true), recipe(o["recipe"]))
            "radio" -> SharedItem.Radio((o["station"] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.content)
            else -> null
        }
    }

    fun melody(tag: String): Pair<TomSong, MelodyRecipe> {
        val o = obj(core.melodyFromTag(NativeCore.normalize(tag)))
        return song(o, melodyLink = true) to recipe(o["recipe"])
    }

    fun melody(recipe: MelodyRecipe): TomSong = song(obj(core.melodySong(recipe.toJson().toString())), melodyLink = true)

    /** A whole song from a tag, the way a "#song:" link builds it. `gen` 3 is the richest arranger. */
    fun song(tag: String, length: String = "full", style: String? = null, key: String? = null, bpm: Double = 0.0, gen: Int = 3): TomSong =
        song(obj(core.songFromTag(NativeCore.normalize(tag), length, style, key, bpm, gen)))

    fun radioTrack(station: String, seed: String, index: Int, quickStart: Boolean): TomSong =
        song(obj(core.radioTrack(station, seed, index.toLong(), quickStart)))

    fun randomTag(seed: String = UUID.randomUUID().toString()): String = core.randomTag(seed)

    fun catalog(): Catalog {
        val o = try { obj(core.catalog()) } catch (_: TomException) { return Catalog(emptyList(), emptyList()) }
        fun str(d: JsonObject, k: String) = (d[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
        val styles = (o["styles"] as? JsonArray).orEmpty().mapNotNull { e ->
            val d = e as? JsonObject ?: return@mapNotNull null
            StyleInfo(str(d, "id") ?: return@mapNotNull null, str(d, "name") ?: return@mapNotNull null, str(d, "blurb") ?: "", str(d, "key") ?: "C",
                str(d, "mode") ?: "major", (d["bpm"] as? JsonPrimitive)?.doubleOrNull ?: 100.0, str(d, "color") ?: "#6fcf97")
        }
        val stations = (o["stations"] as? JsonArray).orEmpty().mapNotNull { e ->
            val d = e as? JsonObject ?: return@mapNotNull null
            StationInfo(str(d, "id") ?: return@mapNotNull null, str(d, "name") ?: return@mapNotNull null)
        }
        return Catalog(styles, stations)
    }

    fun render(song: TomSong): RenderedSong {
        val a = core.render(song.json)
        val notes = (Json.parseToJsonElement(a.eventsJson) as? JsonArray).orEmpty().mapNotNull { e ->
            val d = e as? JsonObject ?: return@mapNotNull null
            val track = (d["track"] as? JsonPrimitive)?.content ?: return@mapNotNull null
            val t = (d["t"] as? JsonPrimitive)?.doubleOrNull ?: return@mapNotNull null
            val dur = (d["dur"] as? JsonPrimitive)?.doubleOrNull ?: return@mapNotNull null
            NoteEvent(
                track, (d["midi"] as? JsonPrimitive)?.doubleOrNull, (d["drum"] as? JsonPrimitive)?.takeIf { it !is JsonNull }?.content,
                t, dur, (d["vel"] as? JsonPrimitive)?.doubleOrNull ?: 0.8,
            )
        }
        return RenderedSong(song, a.pcm, a.seconds, a.bpm, notes)
    }

    /** A WAV or MIDI file of the song, rendered on demand (the played copy keeps only audio and notes). */
    fun export(song: TomSong, midi: Boolean): ByteArray = core.export(song.json, midi)

    // ── Composer ──────────────────────────────────────────────────────────────────────────────────────

    /** A blueprint's song, with its link and title, from the engine. */
    fun song(blueprint: Blueprint): TomSong {
        val s = song(obj(core.songLink(blueprint.json)))
        // The engine names a song from its origin tag; the title typed in the Composer wins (the link and notes do not change).
        val typed = blueprint.title
        return if (typed.isBlank() || typed == "Untitled") s else s.copy(title = typed)
    }

    fun render(blueprint: Blueprint): RenderedSong = render(song(blueprint))

    fun makeBlock(kind: String): JsonObject = obj(core.makeBlock(kind))["block"] as? JsonObject ?: throw TomException("No block.")

    /** "Surprise me" for one block. */
    fun autoBlock(blueprint: Blueprint, block: BlockInfo, seed: String = UUID.randomUUID().toString(), rich: Boolean = true): BlockInfo =
        BlockInfo(obj(core.autoBlock(blueprint.json, block.raw.toString(), seed, rich))["block"] as? JsonObject ?: throw TomException("No block."))

    /** Finish the arrangement (and with [reroll], redo every unlocked block). */
    fun autoFill(blueprint: Blueprint, reroll: Boolean, length: String = "full", seed: String = UUID.randomUUID().toString()): Blueprint =
        Blueprint(obj(core.autoFill(blueprint.json, seed, reroll, length, true))["song"] as? JsonObject ?: throw TomException("No song."))

    /** Seconds in all, and the second each block starts. */
    fun timeline(blueprint: Blueprint): Timeline {
        val o = obj(core.validate(blueprint.json))
        return Timeline((o["seconds"] as? JsonPrimitive)?.doubleOrNull ?: 0.0, (o["starts"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.doubleOrNull })
    }

    fun blockTypes(): List<BlockType> {
        val a = try { Json.parseToJsonElement(core.blockTypes()) as? JsonArray } catch (_: Exception) { null } ?: return emptyList()
        return a.mapNotNull { e ->
            val d = e as? JsonObject ?: return@mapNotNull null
            BlockType((d["id"] as? JsonPrimitive)?.content ?: return@mapNotNull null, (d["bars"] as? JsonPrimitive)?.doubleOrNull?.toInt() ?: return@mapNotNull null)
        }
    }

    companion object {
        val shared: Tom by lazy { Tom(JniBackend()) }
    }
}
