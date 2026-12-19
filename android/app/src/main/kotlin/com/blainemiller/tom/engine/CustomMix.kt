package com.blainemiller.tom.engine

import java.io.File

/** A listener's own set of genres for Radio. The picks live in the station id ("mix:jazz,lofi"), which the core understands. */
object CustomMix {
    const val NAME = "Custom mix"
    /** In catalog order so the same picks give the same id. Nothing picked gives null (nothing to play). */
    fun station(picked: Collection<String>, catalog: List<StyleInfo>): StationInfo? {
        val ids = catalog.map { it.id }.filter { it in picked }
        return if (ids.isEmpty()) null else StationInfo("mix:" + ids.joinToString(","), NAME)
    }
    fun isCustom(s: StationInfo?) = s?.id?.startsWith("mix:") == true
}

/** The saved picks, kept on this device only. */
class CustomMixStore(dir: File) {
    private val file = File(dir, "custom-mix.txt")
    fun saved(catalog: List<StyleInfo>): Set<String> {
        val have = catalog.map { it.id }.toSet()
        return runCatching { file.readText().split(',').map { it.trim() }.filter { it in have }.toSet() }.getOrDefault(emptySet())
    }
    fun save(picked: Collection<String>) { runCatching { file.parentFile?.mkdirs(); file.writeText(picked.joinToString(",")) } }
}
