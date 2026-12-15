package com.blainemiller.tom.data

import com.blainemiller.tom.engine.MelodyRecipe
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import java.io.File

/** Remembers the Melody Machine's dials between launches (melody-recipe.json). */
class RecipeStore(directory: File) {
    private val file = File(directory, "melody-recipe.json")

    fun load(): MelodyRecipe? = try { (Json.parseToJsonElement(file.readText()) as? JsonObject)?.let(MelodyRecipe::fromJson) } catch (_: Exception) { null }

    fun save(r: MelodyRecipe) {
        try {
            file.parentFile?.mkdirs()
            val tmp = File(file.parentFile, file.name + ".tmp")
            tmp.writeText(r.toJson().toString())
            if (!tmp.renameTo(file)) { file.delete(); tmp.renameTo(file) }
        } catch (_: Exception) { /* not worth a crash */ }
    }
}
