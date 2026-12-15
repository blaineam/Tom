// Generated from apple/TomKit/.../SoundCatalog.swift (itself generated from lib/sounds.mjs). Keep them in step.
package com.blainemiller.tom.engine

object SoundCatalog {
    /** Sound id -> name shown in the picker. */
    val names: Map<String, String> = mapOf(
        "sawLead" to "Saw lead",
        "square" to "Square",
        "pulse" to "Thin pulse",
        "triangle" to "Triangle",
        "softSynth" to "Soft synth",
        "synthBrass" to "Synth brass",
        "supersaw" to "Supersaw",
        "sawPluck" to "Saw pluck",
        "pluck" to "Pluck",
        "nylon" to "Nylon guitar",
        "harp" to "Harp",
        "epiano" to "Electric piano",
        "wurli" to "Wurlitzer",
        "piano" to "Piano",
        "vibes" to "Vibraphone",
        "marimba" to "Marimba",
        "kalimba" to "Kalimba",
        "steelPan" to "Steel pan",
        "musicBox" to "Music box",
        "celesta" to "Celesta",
        "glass" to "Glass chime",
        "chipBell" to "8-bit ding",
        "flute" to "Flute",
        "whistle" to "Whistle",
        "clarinet" to "Clarinet",
        "sax" to "Saxophone",
        "horn" to "French horn",
        "brass" to "Brass",
        "strings" to "Strings",
        "pizz" to "Pizzicato",
        "fiddle" to "Fiddle",
        "steel" to "Pedal steel",
        "harmonica" to "Harmonica",
        "melodica" to "Melodica",
        "organ" to "Organ",
        "clav" to "Clavinet",
        "leadGuitar" to "Lead guitar",
    )

    /** The sounds that suit each style's lead. */
    val leads: Map<String, List<String>> = mapOf(
        "synthwave" to listOf("synthBrass", "softSynth", "square", "supersaw", "epiano"),
        "pop" to listOf("softSynth", "whistle", "marimba", "kalimba", "nylon", "epiano", "piano"),
        "chip" to listOf("pulse", "triangle", "softSynth"),
        "lofi" to listOf("wurli", "vibes", "nylon", "kalimba", "sax", "clarinet", "flute", "piano"),
        "marimba" to listOf("kalimba", "steelPan", "vibes", "pluck", "whistle", "flute", "nylon"),
        "jazz" to listOf("piano", "sax", "clarinet", "flute", "nylon", "wurli"),
        "orchestral" to listOf("strings", "flute", "clarinet", "harp", "piano"),
        "hiphop" to listOf("epiano", "whistle", "sax", "kalimba", "wurli", "softSynth", "piano", "strings"),
        "rock" to listOf("organ", "synthBrass", "harmonica"),
        "reggae" to listOf("organ", "sax", "steelPan", "whistle", "harmonica", "flute"),
        "edm" to listOf("sawPluck", "softSynth", "synthBrass", "whistle", "piano"),
        "country" to listOf("fiddle", "harmonica", "nylon", "whistle", "piano"),
        "funk" to listOf("sax", "synthBrass", "clav", "organ", "wurli", "whistle"),
    )
}
