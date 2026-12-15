package com.blainemiller.tom

import com.blainemiller.tom.engine.NativeCore
import com.blainemiller.tom.engine.SharedItem
import com.blainemiller.tom.engine.Tom
import com.blainemiller.tom.engine.TomException
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/** The Kotlin wrapper's own logic, against a fake engine. */
class WrapperTest {
    private val fake = FakeBackend()
    private val tom = Tom(fake)

    @Test fun tagsAreNormalisedNfkdAndLowerCaseBeforeTheEngineSeesThem() {
        tom.melody("Café ÉCOLE")
        assertEquals("melody:" + "café école", fake.calls.last())
        // Compatibility forms fold too: the fullwidth "ＡＢ" and the ligature "ﬁ".
        tom.song("ＡＢ ﬁ")
        assertEquals("song:ab fi:full:null", fake.calls.last())
        assertEquals("tom", NativeCore.normalize("TOM"))
        assertEquals("i", NativeCore.normalize("I"))   // lower-casing must not depend on the device's locale
    }

    @Test fun melodyTakesItsLinkFromTheRecipeAndKeepsTheBlueprint() {
        val (song, recipe) = tom.melody("hello-tom")
        assertEquals("#hello-tom&bpm=108", song.link)
        assertEquals("Tune hello-tom", song.title)
        assertEquals("pop", song.style); assertEquals("C", song.key); assertEquals(108.0, song.bpm, 0.0)
        assertTrue(song.json.contains("\"notes\":[1,2]"))
        assertEquals("hello-tom", recipe.tag); assertEquals(8, recipe.bars); assertTrue(recipe.chords)
    }

    @Test fun recipeRoundTripsThroughJson() {
        val (_, r) = tom.melody("abc")
        assertEquals(r, com.blainemiller.tom.engine.MelodyRecipe.fromJson(r.toJson()))
        val song = tom.melody(r.copy(bpm = 120))
        assertEquals("#abc&bpm=108", song.link)
        assertEquals("recipe", fake.calls.last())
    }

    @Test fun decodeUnderstandsEveryKindOfLink() {
        fake.decodeResult = """{"kind":"song","song":{"title":"S","style":"jazz","key":"F","mode":"dorian","bpm":96},"link":"#song:quiet-owl-7","title":"Quiet Owl"}"""
        val s = tom.decode("#song:quiet-owl-7") as SharedItem.Song
        assertEquals("Quiet Owl", s.song.title); assertEquals("#song:quiet-owl-7", s.song.link); assertEquals("jazz", s.song.style)

        fake.decodeResult = """{"kind":"radio","station":"jazz"}"""
        assertEquals("jazz", (tom.decode("#radio:jazz") as SharedItem.Radio).station)
        fake.decodeResult = """{"kind":"radio","station":null}"""
        assertNull((tom.decode("#radio") as SharedItem.Radio).station)

        fake.decodeResult = """{"kind":"none"}"""
        assertNull(tom.decode("#"))
    }

    @Test fun engineErrorsBecomeTomExceptionsWithTheEnginesWords() {
        fake.decodeResult = """{"error":"Unknown style \"zydeco\""}"""
        try { tom.decode("#song:x&style=zydeco"); fail() } catch (e: TomException) { assertEquals("Unknown style \"zydeco\"", e.message) }
        fake.decodeResult = "not json"
        try { tom.decode("#x"); fail() } catch (e: TomException) { assertEquals("The engine sent something unexpected.", e.message) }
        fake.failRender = "bad blueprint"
        try { tom.render(song()); fail() } catch (e: TomException) { assertEquals("bad blueprint", e.message) }
    }

    @Test fun catalogListsStylesAndStations() {
        val c = tom.catalog()
        assertEquals(listOf("pop", "jazz"), c.styles.map { it.id })
        assertEquals(96.0, c.styles[1].bpm, 0.0)
        assertEquals(listOf("mix", "jazz"), c.stations.map { it.id })
    }

    @Test fun renderKeepsAudioAndNotes() {
        val r = tom.render(song())
        assertEquals(4410, r.frames); assertEquals(0.1, r.seconds, 0.0)
        assertEquals(2, r.notes.size)
        assertEquals(60.0, r.notes[0].midi!!, 0.0); assertNull(r.notes[0].drum)
        assertNull(r.notes[1].midi); assertEquals("kick", r.notes[1].drum)
        assertNotNull(tom.export(song(), midi = true)); assertFalse(tom.export(song(), midi = false).isEmpty())
    }

    @Test fun randomTagComesFromTheEngine() { assertEquals("tag-abcd", tom.randomTag("abcdef")) }
}
