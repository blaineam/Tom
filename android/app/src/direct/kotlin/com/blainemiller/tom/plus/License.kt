package com.blainemiller.tom.plus

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.doubleOrNull
import java.util.Base64

internal fun json(text: String): JsonObject? = try { Json.parseToJsonElement(text) as? JsonObject } catch (_: Exception) { null }
internal fun JsonObject.text(k: String): String? = (this[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
internal fun JsonObject.whole(k: String): Long? = (this[k] as? JsonPrimitive)?.takeIf { !it.isString }?.doubleOrNull?.toLong()
internal fun JsonObject.texts(k: String): List<String>? = (this[k] as? JsonArray)?.map { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content ?: return null }

/**
 * Licences from the shared licensing service: `TOM1.<base64url JSON claims>.<base64url Ed25519 signature>`, signed over
 * the ASCII text `TOM1.<payload>`. Claims: `v` (1), `id` (the unit of revocation), `p` (the app it is for), `f`
 * (features, `plus` is Tom Plus), `a` (account), `exp` (0 = never) and `h` (masked holder, display only). The service
 * mints short licences for subscriptions and the app refreshes them; a missed refresh never locks anyone out before
 * `exp` plus a week. The desktop app's `licence/verify.rs` is the same check, and both run the service's shared vectors.
 */
object License {
    const val PREFIX = "TOM1"
    const val APP = "tom-android"
    const val FEATURE = "plus"
    const val GRACE_SECONDS = 7L * 24 * 3600

    data class Claims(val id: String, val app: String, val features: List<String>, val account: String, val expires: Long, val holder: String)

    enum class Problem { Malformed, Signature, Product, Expired, Revoked, AccountMismatch }

    sealed interface Result {
        /** Good now. [graceEnds] is set past `exp`, living on the offline week. */
        data class Valid(val claims: Claims, val graceEnds: Long? = null) : Result
        data class Invalid(val problem: Problem) : Result
    }

    /** Checks [token] in the format's fixed order: shape, signature, claims, app, revocation, account, expiry. Never throws. */
    fun verify(
        token: String, now: Long, keys: List<String>, revoked: Set<String> = emptySet(),
        prefix: String = PREFIX, app: String = APP, grace: Long = GRACE_SECONDS, account: String? = null,
    ): Result {
        fun no(p: Problem) = Result.Invalid(p)
        val parts = token.trim().split('.')
        if (parts.size != 3 || parts[0] != prefix) return no(Problem.Malformed)
        val signature = strictB64(parts[2])?.takeIf { it.size == 64 } ?: return no(Problem.Malformed)
        if (!signedByAny(keys, "${parts[0]}.${parts[1]}", signature)) return no(Problem.Signature)
        val o = strictB64(parts[1])?.let { json(String(it, Charsets.UTF_8)) } ?: return no(Problem.Malformed)
        if ((o["v"] as? JsonPrimitive)?.takeIf { !it.isString }?.doubleOrNull != 1.0) return no(Problem.Malformed)
        val c = Claims(
            id = o.text("id")?.ifEmpty { null } ?: return no(Problem.Malformed), app = o.text("p") ?: "",
            features = (o["f"] as? JsonArray).orEmpty().mapNotNull { (it as? JsonPrimitive)?.takeIf { p -> p.isString }?.content },
            account = o.text("a")?.ifEmpty { null } ?: return no(Problem.Malformed), expires = o.whole("exp") ?: 0, holder = o.text("h") ?: "",
        )
        if (c.app != app) return no(Problem.Product)
        if (c.id in revoked) return no(Problem.Revoked)
        if (account != null && account != c.account) return no(Problem.AccountMismatch)
        if (c.expires == 0L || now < c.expires) return Result.Valid(c)
        return if (now < c.expires + grace) Result.Valid(c, c.expires + grace) else no(Problem.Expired)
    }

    internal fun signedByAny(keys: List<String>, text: String, signature: ByteArray): Boolean =
        keys.any { k -> strictB64(k)?.takeIf { it.size == 32 }?.let { Ed25519.verify(it, text.toByteArray(Charsets.US_ASCII), signature) } == true }

    /** Strict unpadded base64url: padding, the standard alphabet, whitespace and non-canonical input are refused. */
    internal fun strictB64(s: String): ByteArray? {
        if (s.isEmpty() || s.any { it !in 'A'..'Z' && it !in 'a'..'z' && it !in '0'..'9' && it != '-' && it != '_' }) return null
        return try {
            Base64.getUrlDecoder().decode(s).takeIf { Base64.getUrlEncoder().withoutPadding().encodeToString(it) == s }
        } catch (_: IllegalArgumentException) { null }
    }
}

/** The signed revocation list `TOMR1.<base64url {"iat":int,"ids":[…]}>.<signature>`: only the newest one counts. */
data class Revocations(val issued: Long, val ids: Set<String>) {
    /** [text] when it is a validly signed list newer than this one; otherwise this one. */
    fun newest(text: String, keys: List<String>, prefix: String = License.PREFIX): Revocations {
        val parts = text.trim().split('.')
        if (parts.size != 3 || parts[0] != prefix.removeSuffix("1") + "R1") return this
        val sig = License.strictB64(parts[2])?.takeIf { it.size == 64 } ?: return this
        if (!License.signedByAny(keys, "${parts[0]}.${parts[1]}", sig)) return this
        val o = License.strictB64(parts[1])?.let { json(String(it, Charsets.UTF_8)) } ?: return this
        val ids = o.texts("ids") ?: return this
        val at = o.whole("iat") ?: 0
        return if (at > issued) Revocations(at, ids.toSet()) else this
    }

    companion object { val NONE = Revocations(0, emptySet()) }
}
