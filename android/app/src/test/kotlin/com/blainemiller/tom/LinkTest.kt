package com.blainemiller.tom

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class LinkTest {
    @Test fun websiteLinksPassThroughForTheEngineToRead() {
        val url = "https://wemiller.com/tools/tom/app/#song:quiet-owl-7&length=short"
        assertEquals(url, LinkParser.normalize(url))
        assertTrue(LinkParser.isOurs(url)); assertFalse(LinkParser.isOurs("https://example.com/tools/tom/app/#x"))
    }

    @Test fun customSchemeLinksBecomeHashes() {
        assertEquals("#song:quiet-owl-7&length=short", LinkParser.normalize("tom://open#song:quiet-owl-7&length=short"))
        assertEquals("#song=abc", LinkParser.normalize("tom:#song=abc"))
        assertEquals("radio", LinkParser.normalize("tom://radio")); assertEquals("radio", LinkParser.normalize("tom://"))
        assertEquals("radio:jazz", LinkParser.normalize("TOM://radio/jazz"))
        assertEquals("song:quiet-owl", LinkParser.normalize("tom://song/quiet-owl"))
        assertEquals("sunny-day", LinkParser.normalize("tom://sunny-day"))
    }

    @Test fun plainTextIsTrimmedAndKept() { assertEquals("a few words", LinkParser.normalize("  a few words \n")) }

    @Test fun shareUrlsUseTheWebsiteBase() {
        assertEquals("https://wemiller.com/tools/tom/app/#song:x", LinkParser.shareUrl("#song:x"))
    }
}
