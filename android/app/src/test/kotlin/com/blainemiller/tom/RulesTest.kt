package com.blainemiller.tom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Owner rules, checked on every test run: no yellow, gold or amber; no prices; no Play Billing. */
class RulesTest {
    private val sources: List<File> by lazy {
        val root = File(System.getProperty("tom.repo") ?: "..", "android")
        listOf("main", "play", "direct").flatMap { File(root, "app/src/$it").walkTopDown() }.filter { it.isFile && it.extension in setOf("kt", "xml", "kts", "c", "txt") } +
            listOf(File(root, "app/build.gradle.kts"), File(root, "../docs/NATIVE.md")).filter { it.exists() }
    }

    @Test fun sourcesWereFound() { assertTrue("found ${sources.size}", sources.size > 20) }

    @Test fun noWarmYellowOrOrangeColoursAnywhereInTheApp() {
        val hex = Regex("""(?:#[0-9a-fA-F]{2}|0x[Ff][Ff])([0-9a-fA-F]{6})\b|#([0-9a-fA-F]{6})\b""")
        val bad = mutableListOf<String>()
        for (f in sources) for ((i, line) in f.readLines().withIndex()) {
            if (f.name == "SafeColor.kt") continue      // it names the colours it removes
            for (m in hex.findAll(line)) {
                val h = "#" + (m.groups[1]?.value ?: m.groups[2]!!.value)
                val hue = SafeColor.hue(h)
                if (hue in 14.0..75.0) bad += "${f.name}:${i + 1} $h (hue ${hue.toInt()})"
            }
        }
        assertTrue("warm colours: $bad", bad.isEmpty())
    }

    @Test fun noBannedColourWords() {
        val words = Regex("""\b(amber|gold|golden|yellow|yellowish)\b""", RegexOption.IGNORE_CASE)
        val bad = sources.filter { it.name !in setOf("SafeColor.kt", "RulesTest.kt", "NATIVE.md") }.flatMap { f -> f.readLines().withIndex().filter { words.containsMatchIn(it.value) }.map { "${f.name}:${it.index + 1}" } }
        assertTrue("colour words: $bad", bad.isEmpty())
    }

    @Test fun noPlayBillingNoPricesNoInternet() {
        val manifest = File(sources.first { it.name == "AndroidManifest.xml" }.path).readText()
        assertTrue(!manifest.contains("android.permission.INTERNET"))
        assertTrue("the Play edition has no manifest of its own", sources.none { it.path.contains("src/play") && it.name == "AndroidManifest.xml" })
        val gradle = File(sources.first { it.name == "build.gradle.kts" }.path).readText()
        assertTrue(!gradle.contains("billing", ignoreCase = true))
        val price = Regex("""\$\s?\d|\d\s?(USD|EUR)|€\s?\d|£\s?\d|per month|per year|/mo\b|/yr\b""", RegexOption.IGNORE_CASE)
        val bad = sources.filter { it.extension in setOf("kt", "xml") }.flatMap { f -> f.readLines().withIndex().filter { price.containsMatchIn(it.value) }.map { "${f.name}:${it.index + 1}" } }
        assertTrue("prices: $bad", bad.isEmpty())
        assertTrue(sources.none { it.extension == "kt" && it.readText().contains("billingclient", ignoreCase = true) })
    }

    @Test fun engineStyleColoursAreMadeSafe() {
        // The core palette, plus warm colours an older build or a shared file could still carry: all must come out safe.
        val engine = listOf("#18c8ff", "#2fbf71", "#3ddc84", "#4aa3df", "#7d8ea3", "#b36bff", "#d9534f", "#c9a0dc", "#6fb7b0", "#e256a8", "#ff6f91", "#36d1c4", "#8fa4ff", "#ffb000", "#ff8a3d", "#e0b36a")
        for (c in engine) {
            val safe = SafeColor.safeHex(c)
            assertTrue("$c -> $safe", SafeColor.hue(safe) !in 14.0..75.0)
        }
        assertEquals("#4aa3df", SafeColor.safeHex("#4aa3df"))           // cool colours are left alone
        assertEquals("#d9534f", SafeColor.safeHex("#d9534f"))           // so is red
    }
}

class CoverAndBackTest {
    @org.junit.Test fun everyStyleColourGetsAWarmFreeCover() {
        val colours = listOf("#18c8ff", "#2fbf71", "#3ddc84", "#4aa3df", "#7d8ea3", "#b36bff", "#d9534f", "#c9a0dc", "#6fb7b0", "#e256a8", "#ff6f91",
            "#36d1c4", "#8fa4ff", "#ffb000", "#ff8a3d", "#e0b36a", "#ffd23f", "#d98b3a")
        val hues = HashSet<Int>()
        for (c in colours) {
            val p = com.blainemiller.tom.playback.CoverArt.palette(c)
            for (h in listOf(p.aH, p.bH)) org.junit.Assert.assertFalse("$c gave warm hue $h", h in 14.0..76.0)
            hues.add(p.aH.toInt() / 10)
        }
        org.junit.Assert.assertTrue("covers should differ by genre", hues.size >= 6)
        org.junit.Assert.assertEquals(com.blainemiller.tom.playback.CoverArt.hash("a|b"), com.blainemiller.tom.playback.CoverArt.hash("a|b"))
    }

    @org.junit.Test fun backAsksForTheFirstSongTheSameWayItWasMade() {
        org.junit.Assert.assertTrue(com.blainemiller.tom.playback.Radio.quickStart(0))
        org.junit.Assert.assertFalse(com.blainemiller.tom.playback.Radio.quickStart(1))
    }
}

class CustomMixTest {
    private val cat = listOf("jazz", "lofi", "rock").map { com.blainemiller.tom.engine.StyleInfo(it, it, "", "C", "major", 100.0, "#6fcf97") }
    @org.junit.Test fun selectionPersistsAndEmptyIsRefused() {
        val dir = java.nio.file.Files.createTempDirectory("tomcm").toFile()
        val store = com.blainemiller.tom.engine.CustomMixStore(dir)
        org.junit.Assert.assertTrue(store.saved(cat).isEmpty())
        store.save(listOf("rock", "jazz", "gone"))
        org.junit.Assert.assertEquals(setOf("rock", "jazz"), store.saved(cat))
        org.junit.Assert.assertNull(com.blainemiller.tom.engine.CustomMix.station(emptySet(), cat))
        val a = com.blainemiller.tom.engine.CustomMix.station(setOf("rock", "jazz"), cat)!!
        org.junit.Assert.assertEquals("mix:jazz,rock", a.id)
        org.junit.Assert.assertTrue(com.blainemiller.tom.engine.CustomMix.isCustom(a))
        org.junit.Assert.assertFalse(com.blainemiller.tom.engine.CustomMix.isCustom(com.blainemiller.tom.engine.StationInfo("mix", "Mix")))
    }
}
