package com.blainemiller.tom.data

import com.blainemiller.tom.engine.TomSong
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.longOrNull
import kotlinx.serialization.json.put
import java.io.File

/** A song the listener kept. The link is all it needs: it rebuilds the exact song, edits included. */
data class SavedSong(val link: String, val title: String, val style: String, val savedAt: Long) {
    val id: String get() = link
}

/** A song Radio played (kept on this device so it can be heard again or saved). */
data class HistoryItem(val link: String, val title: String, val style: String, val station: String, val playedAt: Long) {
    val id: String get() = link
}

/** Reads and writes a small JSON array in the app's own folder, atomically. */
internal class JsonFile(private val file: File) {
    init { file.parentFile?.mkdirs() }

    fun read(): List<JsonObject> {
        val text = try { file.readText() } catch (_: Exception) { return emptyList() }
        val arr = try { Json.parseToJsonElement(text) as? JsonArray } catch (_: Exception) { null } ?: return emptyList()
        return arr.mapNotNull { it as? JsonObject }
    }

    fun write(items: List<JsonObject>) {
        try {
            val tmp = File(file.parentFile, file.name + ".tmp")
            tmp.writeText(JsonArray(items).toString())
            if (!tmp.renameTo(file)) { file.delete(); tmp.renameTo(file) }
        } catch (_: Exception) { /* a full disk must not crash the music */ }
    }
}

internal fun JsonObject.text(k: String) = (this[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
internal fun JsonObject.long(k: String) = (this[k] as? JsonPrimitive)?.longOrNull

/** The listener's saved songs, kept in this app's own folder (library.json). */
class Library(directory: File, private val now: () -> Long = System::currentTimeMillis) {
    private val store = JsonFile(File(directory, "library.json"))
    private val _songs = MutableStateFlow(
        store.read().mapNotNull { o -> SavedSong(o.text("link") ?: return@mapNotNull null, o.text("title") ?: "Untitled", o.text("style") ?: "", o.long("savedAt") ?: 0L) },
    )
    val songs: StateFlow<List<SavedSong>> get() = _songs

    fun contains(link: String) = _songs.value.any { it.link == link }

    fun save(song: TomSong) = save(song.link, song.title, song.style)

    fun save(link: String, title: String, style: String) {
        if (contains(link)) return
        update { listOf(SavedSong(link, title, style, now())) + it }
    }

    fun remove(link: String) = update { list -> list.filterNot { it.link == link } }

    fun toggle(song: TomSong) { if (contains(song.link)) remove(song.link) else save(song) }

    fun rename(link: String, title: String) {
        val t = title.trim()
        if (t.isEmpty()) return
        update { list -> list.map { if (it.link == link) it.copy(title = t) else it } }
    }

    private fun update(change: (List<SavedSong>) -> List<SavedSong>) {
        _songs.value = change(_songs.value)
        store.write(_songs.value.map { buildJsonObject { put("link", it.link); put("title", it.title); put("style", it.style); put("savedAt", it.savedAt) } })
    }
}

/** Radio's play history (radio-history.json), newest first, capped. */
class RadioHistory(directory: File, private val now: () -> Long = System::currentTimeMillis) {
    private val store = JsonFile(File(directory, "radio-history.json"))
    private val _items = MutableStateFlow(
        store.read().mapNotNull { o -> HistoryItem(o.text("link") ?: return@mapNotNull null, o.text("title") ?: "Untitled", o.text("style") ?: "", o.text("station") ?: "", o.long("playedAt") ?: 0L) },
    )
    val items: StateFlow<List<HistoryItem>> get() = _items

    fun remember(song: TomSong, station: String) {
        val item = HistoryItem(song.link, song.title, song.style, station, now())
        _items.value = (listOf(item) + _items.value.filterNot { it.link == song.link }).take(LIMIT)
        store.write(_items.value.map { buildJsonObject { put("link", it.link); put("title", it.title); put("style", it.style); put("station", it.station); put("playedAt", it.playedAt) } })
    }

    companion object { const val LIMIT = 200 }
}
