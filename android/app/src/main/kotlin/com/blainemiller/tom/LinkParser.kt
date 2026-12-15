package com.blainemiller.tom

/**
 * Turns what the system hands the app (an https link from the website, a tom:// link, shared text) into what the
 * engine's decoder reads: a `#hash` or a bare tag.
 *
 *  - `https://wemiller.com/tools/tom/app/#song:quiet-owl-7&length=short` -> the whole URL (the engine reads after `#`)
 *  - `tom://open#my-tag&bpm=96`, `tom:#song=…` -> the part after `#`
 *  - `tom://radio` / `tom://radio/jazz` -> `radio:` / `radio:jazz`; `tom://song/quiet-owl` -> `song:quiet-owl`; `tom://some-tag` -> `some-tag`
 */
object LinkParser {
    const val SHARE_BASE = "https://wemiller.com/tools/tom/app/"
    private const val HOST = "wemiller.com"

    fun isOurs(uri: String): Boolean {
        val u = uri.trim()
        return u.startsWith("tom:", ignoreCase = true) || (u.startsWith("https://$HOST/tools/tom/", ignoreCase = true))
    }

    fun normalize(raw: String): String {
        val text = raw.trim()
        if (!text.startsWith("tom:", ignoreCase = true)) return text
        val rest = text.substring(4).removePrefix("//")
        val hash = rest.indexOf('#')
        if (hash >= 0) return rest.substring(hash)
        val path = rest.trim('/')
        return when {
            path.isEmpty() -> "radio"
            path == "radio" -> "radio"
            path.startsWith("radio/") -> "radio:" + path.removePrefix("radio/")
            path.startsWith("song/") -> "song:" + path.removePrefix("song/")
            else -> path
        }
    }

    fun shareUrl(link: String) = SHARE_BASE + link
}
