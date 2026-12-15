package com.blainemiller.tom.engine

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull

private fun JsonObject.with(key: String, value: JsonElement?): JsonObject =
    JsonObject(toMutableMap().also { if (value == null) it.remove(key) else it[key] = value })

private fun JsonObject.str(k: String) = (this[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
private fun JsonObject.num(k: String) = (this[k] as? JsonPrimitive)?.doubleOrNull
private fun JsonObject.flag(k: String) = (this[k] as? JsonPrimitive)?.booleanOrNull

/** One section of a song (an intro, a verse, a chorus…). Immutable: every change returns a new block. */
data class BlockInfo(val raw: JsonObject) {
    val id: String get() = raw.str("id") ?: ""
    val kind: String get() = raw.str("type") ?: "verse"
    val bars: Int get() = raw.num("bars")?.toInt() ?: 8
    val locked: Boolean get() = raw.flag("locked") ?: false
    val progression: String get() = raw.str("progression") ?: ""

    fun withBars(v: Int) = BlockInfo(raw.with("bars", JsonPrimitive(v)))
    fun withLocked(v: Boolean) = BlockInfo(raw.with("locked", JsonPrimitive(v)))
    fun withProgression(v: String) = BlockInfo(raw.with("progression", if (v.isEmpty()) null else JsonPrimitive(v)))

    private val layers: JsonObject get() = raw["layers"] as? JsonObject ?: JsonObject(emptyMap())
    private val melody: JsonObject get() = raw["melody"] as? JsonObject ?: JsonObject(emptyMap())

    fun layer(k: String): Boolean = layers.flag(k) ?: false
    fun withLayer(k: String, on: Boolean) = BlockInfo(raw.with("layers", layers.with(k, JsonPrimitive(on))))
    fun layerText(k: String): String = layers.str(k) ?: ""
    /** Drums and filter are words; a filter of "none" is simply absent. */
    fun withLayerText(k: String, v: String) =
        BlockInfo(raw.with("layers", layers.with(k, if ((v.isEmpty() || v == "none") && k == "filter") null else JsonPrimitive(v))))
    fun melodyNum(k: String, default: Double): Double = melody.num(k) ?: default
    fun melodyText(k: String, default: String): String = melody.str(k) ?: default
    fun withMelody(k: String, v: JsonElement) = BlockInfo(raw.with("melody", melody.with(k, v)))
}

/** A song blueprint you can edit: blocks, layers, melody dials, style, key and tempo. */
data class Blueprint(val root: JsonObject) {
    val title: String get() = root.str("title") ?: "Untitled"
    val style: String get() = root.str("style") ?: "pop"
    val key: String get() = root.str("key") ?: "C"
    val mode: String get() = root.str("mode") ?: "major"
    val bpm: Int get() = root.num("bpm")?.toInt() ?: 100
    val json: String get() = root.toString()

    fun withTitle(v: String) = Blueprint(root.with("title", JsonPrimitive(v)))
    fun withStyle(v: String) = Blueprint(root.with("style", JsonPrimitive(v)))
    fun withKey(v: String) = Blueprint(root.with("key", JsonPrimitive(v)))
    fun withMode(v: String) = Blueprint(root.with("mode", JsonPrimitive(v)))
    /** Marks the song as changed by hand, so its link carries the whole blueprint (`#song=…`) instead of rebuilding from the tag. */
    fun markEdited() = Blueprint(root.with("edited", JsonPrimitive(true)))
    fun withBpm(v: Int) = Blueprint(root.with("bpm", JsonPrimitive(v)))

    val blocks: List<BlockInfo> get() = (root["blocks"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonObject)?.let(::BlockInfo) }
    fun withBlocks(b: List<BlockInfo>) = Blueprint(root.with("blocks", JsonArray(b.map { it.raw })))

    fun update(id: String, change: (BlockInfo) -> BlockInfo): Blueprint {
        val b = blocks
        if (b.none { it.id == id }) return this
        return withBlocks(b.map { if (it.id == id) change(it) else it })
    }

    /** Swap a block with its neighbour. The ending hit never moves and nothing moves past it. */
    fun move(id: String, by: Int): Blueprint {
        val b = blocks.toMutableList()
        val i = b.indexOfFirst { it.id == id }
        if (i < 0 || b[i].kind == "hit") return this
        val j = i + by
        if (j < 0 || j >= b.size || b[j].kind == "hit") return this
        val t = b[i]; b[i] = b[j]; b[j] = t
        return withBlocks(b)
    }

    fun remove(id: String) = withBlocks(blocks.filter { it.id != id })

    /** New blocks go before the ending hit, if there is one. */
    fun insert(block: JsonObject, after: String? = null): Blueprint {
        val b = blocks.toMutableList()
        val hit = b.indexOfFirst { it.kind == "hit" }.let { if (it < 0) b.size else it }
        val at = after?.let { a -> b.indexOfFirst { it.id == a }.takeIf { it >= 0 }?.plus(1) } ?: hit
        b.add(minOf(at, hit), BlockInfo(block))
        return withBlocks(b)
    }

    fun duplicate(id: String, stamp: Long = System.currentTimeMillis()): Blueprint {
        val src = blocks.firstOrNull { it.id == id } ?: return this
        if (src.kind == "hit") return this
        val copy = BlockInfo(src.raw.with("id", JsonPrimitive(id + "c" + java.lang.Long.toString(stamp % 100000, 36)))).withLocked(false)
        return insert(copy.raw, after = id)
    }

    /** Only one block, for "play this block". */
    fun solo(id: String) = withBlocks(blocks.filter { it.id == id })

    companion object {
        val layerLabels = listOf("pad" to "Chords", "arp" to "Arp", "bass" to "Bass", "lead" to "Melody", "counter" to "Counter", "bells" to "Bells", "octaves" to "Octaves", "riser" to "Riser", "crash" to "Crash")

        fun parse(json: String): Blueprint? = try { (Json.parseToJsonElement(json) as? JsonObject)?.let(::Blueprint) } catch (_: Exception) { null }
    }
}

data class BlockType(val id: String, val bars: Int) { val name: String get() = id.replaceFirstChar(Char::uppercase) }

data class Timeline(val seconds: Double, val starts: List<Double>)

