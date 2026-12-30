package com.blainemiller.tom.plus

import com.blainemiller.tom.engine.Blueprint

/** The four stems of a song, the same split as Apple's `Tom.stems`: each is the whole song with the other layers off. */
object Stems {
    private class Part(val name: String, val keep: Set<String>, val drums: Boolean)
    private val parts = listOf(
        Part("Drums", setOf("crash", "riser"), true), Part("Bass", setOf("bass"), false),
        Part("Harmony", setOf("pad", "arp"), false), Part("Melody", setOf("lead", "counter", "bells", "octaves"), false),
    )
    val names: List<String> = parts.map { it.name }

    /** One blueprint per stem. The ending chord is in every one, which keeps them the same length. */
    fun of(b: Blueprint): List<Blueprint> = parts.map { p ->
        b.withBlocks(b.blocks.map { blk ->
            val on = Blueprint.layerLabels.fold(blk) { x, (k, _) -> x.withLayer(k, k in p.keep && blk.layer(k)) }
            if (p.drums) on else on.withLayerText("drums", "none")
        })
    }
}

data class Channel(val level: Float = 1f, val muted: Boolean = false, val solo: Boolean = false)

/** The mixer's faders: solo wins over mute, muted parts are silent, levels run from 0 to 1.5 (the sliders stop at 1.2). */
data class StemMix(val channels: List<Channel>) {
    constructor(count: Int) : this(List(count) { Channel() })
    fun with(i: Int, change: (Channel) -> Channel) = StemMix(channels.mapIndexed { n, c -> if (n == i) change(c) else c })
    fun gains(): FloatArray {
        val solo = channels.any { it.solo }
        return FloatArray(channels.size) { i -> channels[i].let { c -> if (if (solo) c.solo else !c.muted) c.level.coerceIn(0f, 1.5f) else 0f } }
    }
}
