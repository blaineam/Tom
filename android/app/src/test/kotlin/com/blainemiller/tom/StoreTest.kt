package com.blainemiller.tom

import com.blainemiller.tom.data.Library
import com.blainemiller.tom.data.RadioHistory
import com.blainemiller.tom.data.RecipeStore
import com.blainemiller.tom.engine.Tom
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class StoreTest {
    @Test fun libraryKeepsSongsAcrossLaunchesNewestFirst() {
        val dir = tempDir()
        var t = 1000L
        val lib = Library(dir) { t++ }
        lib.save(song("#one", "One")); lib.save(song("#two", "Two")); lib.save(song("#one", "One again"))
        assertEquals(listOf("#two", "#one"), lib.songs.value.map { it.link })
        assertTrue(lib.contains("#one"))
        val again = Library(dir)
        assertEquals(listOf("Two", "One"), again.songs.value.map { it.title })
    }

    @Test fun renameRemoveAndToggle() {
        val dir = tempDir()
        val lib = Library(dir)
        lib.save("#a", "Alpha", "pop")
        lib.rename("#a", "  Beta  "); assertEquals("Beta", lib.songs.value.single().title)
        lib.rename("#a", "   "); assertEquals("Beta", lib.songs.value.single().title)     // blank names are ignored
        lib.toggle(song("#a")); assertFalse(lib.contains("#a"))
        lib.toggle(song("#a")); assertTrue(lib.contains("#a"))
        lib.remove("#a"); assertTrue(Library(dir).songs.value.isEmpty())
    }

    @Test fun aCorruptLibraryFileStartsEmptyInsteadOfCrashing() {
        val dir = tempDir()
        File(dir, "library.json").writeText("{not json")
        assertTrue(Library(dir).songs.value.isEmpty())
    }

    @Test fun historyIsCappedDedupedAndPersisted() {
        val dir = tempDir()
        val h = RadioHistory(dir)
        for (i in 1..RadioHistory.LIMIT + 20) h.remember(song("#s$i", "S$i"), "Jazz")
        h.remember(song("#s30", "S30"), "Pop")
        assertEquals(RadioHistory.LIMIT, h.items.value.size)
        assertEquals("#s30", h.items.value.first().link)
        assertEquals(1, h.items.value.count { it.link == "#s30" })
        assertEquals("Pop", RadioHistory(dir).items.value.first().station)
    }

    @Test fun recipeStoreRoundTrips() {
        val dir = tempDir()
        val store = RecipeStore(dir)
        assertNull(store.load())
        val r = Tom(FakeBackend()).melody("abc").second.copy(bpm = 77, progression = "1-4-5-1", sound = "harp")
        store.save(r)
        assertEquals(r, RecipeStore(dir).load())
    }
}
