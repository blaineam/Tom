package com.blainemiller.tom

import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.extras.createExtras
import com.blainemiller.tom.playback.PcmPlayer
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceUntilIdle
import kotlinx.coroutines.test.runTest
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** The Google Play edition: the free features and nothing behind them. */
class PlayEditionTest {
    @Test fun nothingOfTheDirectEditionIsCompiledIn() {
        for (name in listOf("License", "Licence", "Ed25519", "PlusCore", "JniPlusEngine", "Stems", "UrlNet")) assertFalse(name, runCatching { Class.forName("com.blainemiller.tom.plus.$name") }.isSuccess)
        for (field in listOf("PLUS_ON_SALE", "LICENSING_URL", "LICENSING_KEYS")) assertFalse(field, runCatching { BuildConfig::class.java.getField(field) }.isSuccess)
        assertEquals("play", BuildConfig.FLAVOR)
    }

    @OptIn(ExperimentalCoroutinesApi::class)
    @Test fun theAppHasNoExtrasAndTheFreeExportsWork() = runTest {
        val player = PcmPlayer { FakeSink(speed = 1.0) }
        val m = AppModel(Tom(FakeBackend()), player, tempDir(), tempDir(), this, StandardTestDispatcher(testScheduler))
        advanceUntilIdle()
        m.extras = createExtras(m, tempDir(), tempDir(), this)
        assertNull(m.extras)
        for (midi in listOf(false, true)) assertTrue(m.export(m.melody!!.song, midi)!!.name.endsWith(if (midi) ".mid" else ".wav"))
        player.release()
    }

    @Test fun itsSourcesNameNothingItDoesNotHave() {
        val root = File(System.getProperty("tom.repo") ?: "..", "android/app/src")
        val words = Regex("tom plus|optional extra|licen[cs]e key|licensing service|checkout|per month|upgrade|premium", RegexOption.IGNORE_CASE)
        val files = listOf("main", "play").flatMap { File(root, it).walkTopDown().filter { f -> f.isFile && f.extension in setOf("kt", "xml", "c") } }
        assertTrue(files.size > 30)
        val bad = files.flatMap { f -> f.readLines().withIndex().filter { words.containsMatchIn(it.value) }.map { "${f.name}:${it.index + 1}" } }
        assertTrue("$bad", bad.isEmpty())
    }
}
