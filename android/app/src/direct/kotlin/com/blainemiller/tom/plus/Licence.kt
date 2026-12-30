package com.blainemiller.tom.plus

import kotlinx.coroutines.CoroutineDispatcher
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.Job
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.buildJsonObject
import kotlinx.serialization.json.put
import java.io.File
import java.math.BigDecimal
import java.net.HttpURLConnection
import java.net.URI
import java.net.URL
import java.security.SecureRandom

/** One HTTP exchange: (status, body). Throws when there is no answer. */
interface Net { fun call(method: String, url: String, bearer: String?, body: String?): Pair<Int, String> }

/** The real one. https only, no redirects, with time and size limits. */
object UrlNet : Net {
    override fun call(method: String, url: String, bearer: String?, body: String?): Pair<Int, String> {
        require(url.startsWith("https://"))
        val c = URL(url).openConnection() as HttpURLConnection
        try {
            c.requestMethod = method; c.connectTimeout = 15_000; c.readTimeout = 15_000; c.instanceFollowRedirects = false
            c.setRequestProperty("User-Agent", "Tom")
            bearer?.let { c.setRequestProperty("Authorization", "Bearer $it") }
            if (body != null) { c.doOutput = true; c.setRequestProperty("Content-Type", "application/json"); c.outputStream.use { it.write(body.toByteArray()) } }
            val code = c.responseCode
            val text = (if (code >= 400) c.errorStream else c.inputStream)?.use { s ->
                val out = java.io.ByteArrayOutputStream(); val buf = ByteArray(8192)
                while (out.size() < MAX) { val n = s.read(buf); if (n < 0) break; out.write(buf, 0, n) }
                out.toString("UTF-8")
            }
            return code to (text ?: "")
        } finally { c.disconnect() }
    }
    private const val MAX = 1 shl 20
}

/** A plan as the service lists it. Prices are the service's, never written into the app. */
data class PlanInfo(val id: String, val price: Long?, val currency: String?, val trialDays: Long?) {
    val title: String get() = when (id) { "plus-monthly" -> "Tom Plus, monthly"; "plus-yearly" -> "Tom Plus, yearly"; else -> "Tom Plus, once, for good" }
    /** The price with its currency code, or null when the service gave none (Stripe's page then shows it). */
    val priceText: String? get() {
        val code = currency?.uppercase() ?: return null
        val amount = price ?: return null
        return (if (code in WHOLE) "$amount" else BigDecimal.valueOf(amount, 2).toPlainString()) + " " + code
    }
    companion object {
        /** In the order the Plus screen lists them, as on Apple. */
        val IDS = listOf("plus-monthly", "plus-yearly", "plus-lifetime")
        /** Stripe counts these currencies in whole units. */
        private val WHOLE = setOf("BIF", "CLP", "DJF", "GNF", "JPY", "KMF", "KRW", "MGA", "PYG", "RWF", "UGX", "VND", "VUV", "XAF", "XOF", "XPF")
    }
}

/** The plan this device has. [until] is when its key stops by itself if it is not refreshed; null for one bought for good. */
data class Plan(val key: String, val holder: String, val until: Long?)

enum class Outcome(val message: String) {
    Active("Tom Plus is on. Thank you for supporting Tom."),
    Pending("The payment isn't confirmed yet. Tom keeps checking by itself."),
    Nothing("There is no Tom Plus key or purchase on this device yet."),
    Invalid("That key isn't valid for Tom on Android."),
    Offline("Tom couldn't reach the licensing service. Check the connection and try again."),
}

/** What the Plus screen shows. */
data class PlusState(
    val plan: Plan? = null, val pending: Boolean = false, val plans: List<PlanInfo> = emptyList(), val plansLoaded: Boolean = false,
    val busy: Boolean = false, val message: String? = null, /** A Stripe page to open in the browser, once. */ val openUrl: String? = null,
)

/**
 * Tom Plus on the direct Android edition, through the licensing service: the same rules as the desktop app's
 * `licence/mod.rs`. A licence is checked offline against the pinned keys, refreshed in the background, and never taken
 * away by a failed or refused call: it runs out on its own date plus a week.
 */
class Licence(
    private val file: File, private val base: String, private val keys: List<String>, private val net: Net = UrlNet,
    private val worker: CoroutineDispatcher = Dispatchers.IO, private val now: () -> Long = { System.currentTimeMillis() / 1000 },
) {
    private data class Saved(val licence: String? = null, val revocations: String? = null, val installId: String? = null, val session: String? = null, val started: Long = 0)

    private val lock = Any()
    private var saved = Saved()
    private var revoked = Revocations.NONE
    private val _state = MutableStateFlow(PlusState())
    val state: StateFlow<PlusState> get() = _state
    /** Unlocked while the clock is before this. */
    @Volatile private var unlockedUntil = 0L
    val isUnlocked: Boolean get() = now() < unlockedUntil

    init {
        val o = try { json(file.readText()) } catch (_: Exception) { null }
        if (o != null) saved = Saved(o.text("licence"), o.text("revocations"), o.text("installId"), o.text("session"), o.whole("started") ?: 0)
        saved.revocations?.let { revoked = revoked.newest(it, keys) }
        publish()
    }

    private fun check(token: String) = License.verify(token, now(), keys, synchronized(lock) { revoked.ids })
    /** The claims when [token] is Tom Plus now, and when it stops unlocking. */
    private fun plus(token: String): Pair<License.Claims, Long>? {
        val v = check(token) as? License.Result.Valid ?: return null
        if (License.FEATURE !in v.claims.features) return null
        return v.claims to (if (v.claims.expires == 0L) Long.MAX_VALUE else v.claims.expires + License.GRACE_SECONDS)
    }
    private fun publish() {
        val s = synchronized(lock) { saved }
        val p = s.licence?.let(::plus)
        unlockedUntil = p?.second ?: 0
        _state.update { it.copy(plan = p?.let { (c, _) -> Plan(s.licence, c.holder, c.expires.takeIf { e -> e != 0L }) }, pending = s.session != null) }
    }
    private fun save(change: (Saved) -> Saved) {
        synchronized(lock) {
            saved = change(saved)
            val text = buildJsonObject {
                saved.licence?.let { put("licence", it) }; saved.revocations?.let { put("revocations", it) }; saved.installId?.let { put("installId", it) }
                saved.session?.let { put("session", it); put("started", saved.started) }
            }.toString()
            try {
                file.parentFile?.mkdirs()
                val tmp = File(file.path + ".tmp")
                tmp.writeText(text)
                if (!tmp.renameTo(file)) { file.delete(); tmp.renameTo(file) }
            } catch (_: Exception) { /* a full disk: the key still works until the app closes */ }
        }
        publish()
    }

    // ── what the buttons do ───────────────────────────────────────────────────────────────────────────

    private suspend fun task(work: () -> String?) {
        if (_state.value.busy) return
        _state.update { it.copy(busy = true, message = null) }
        val m = try { withContext(worker) { work() } } finally { _state.update { it.copy(busy = false) } }
        _state.update { it.copy(message = m) }
    }
    /** The Plus screen opened: ask for the plans and their prices, unless they are here. */
    suspend fun showPlans() {
        if (_state.value.plans.isNotEmpty()) return
        task { val p = plans(); _state.update { it.copy(plans = p.orEmpty(), plansLoaded = true) }; if (p == null) Outcome.Offline.message else null }
    }
    suspend fun buy(plan: String) = task {
        val url = beginCheckout(plan)
        if (url != null) { _state.update { it.copy(openUrl = url) }; "Finish on Stripe's page in your browser. Tom Plus turns on here by itself once the payment is through." }
        else "Tom couldn't open the payment page. Nothing was charged. Try again in a moment."
    }
    fun opened() = _state.update { it.copy(openUrl = null) }
    suspend fun enter(text: String) = task { restore(text).message }
    fun removeKey() { save { it.copy(licence = null) }; _state.update { it.copy(message = "The key was removed from this device.") } }

    // ── background ────────────────────────────────────────────────────────────────────────────────────

    private var loop: Job? = null
    /**
     * Keeps the licence current while the app runs, and claims a purchase that was started here: quickly while someone is
     * paying, then rarely. Someone who never bought and never started a purchase costs no call at all. Calling it again
     * (the app came back to the front) checks at once.
     */
    fun start(scope: CoroutineScope) {
        loop?.cancel()
        loop = scope.launch {
            var upkeep = true
            while (isActive) {
                val s = synchronized(lock) { saved }
                if (s.licence != null || s.session != null) withContext(worker) {
                    if (upkeep || s.session == null) maintain() else if (claimPending() == Outcome.Active) _state.update { it.copy(message = Outcome.Active.message) }
                }
                upkeep = false
                val waiting = synchronized(lock) { saved.session?.let { now() - saved.started } }
                delay(when { waiting == null -> IDLE; waiting < 15 * 60 -> 5_000L; waiting < 2 * 3600 -> 60_000L; else -> IDLE })
            }
        }
    }

    /** One round of background work; every step is best effort and none can lock anyone out. */
    internal fun maintain(): Outcome {
        val r = call("GET", "/v1/revocations/tom", null, null)
        if (r != null && r.first == 200) {
            val next = synchronized(lock) { revoked }.newest(r.second, keys)
            if (next !== synchronized(lock) { revoked }) { synchronized(lock) { revoked = next }; save { it.copy(revocations = r.second.trim()) } }
        }
        refreshIfDue()
        val claimed = claimPending()
        publish()
        return claimed
    }

    private fun call(method: String, path: String, bearer: String?, body: JsonObject?): Pair<Int, String>? =
        try { net.call(method, base + path, bearer, body?.toString()) } catch (_: Exception) { null }

    private fun refreshIfDue() {
        val token = synchronized(lock) { saved.licence } ?: return
        val due = when (val v = check(token)) {
            is License.Result.Valid -> v.claims.expires != 0L && now() > v.claims.expires - REFRESH_BEFORE
            is License.Result.Invalid -> v.problem == License.Problem.Expired
        }
        if (!due) return
        // Offline or refused (the plan ended, a refund): the stored licence keeps working until its own end and week.
        val r = call("POST", "/v1/licence/refresh", token, buildJsonObject { put("app", License.APP) }) ?: return
        if (r.first == 200) json(r.second)?.text("licence")?.let(::accept)
    }

    /** Keeps a licence if it verifies here, for this app, with Tom Plus in it. */
    private fun accept(token: String): Boolean {
        val t = token.trim()
        if (plus(t) == null) return false
        save { it.copy(licence = t, session = null) }
        return true
    }

    /** The plans on sale with the service's prices, or null when it could not be asked. */
    internal fun plans(): List<PlanInfo>? {
        val r = call("GET", "/v1/plans/tom", null, null) ?: return null
        if (r.first != 200) return null
        val list = json(r.second)?.get("plans") as? JsonArray ?: return null
        return list.mapNotNull { e ->
            val o = e as? JsonObject ?: return@mapNotNull null
            val id = o.text("plan")?.takeIf { it in PlanInfo.IDS } ?: return@mapNotNull null
            PlanInfo(id, o.whole("price_cents"), o.text("currency"), o.whole("free_trial_days")?.takeIf { it > 0 })
        }.sortedBy { PlanInfo.IDS.indexOf(it.id) }
    }

    /** Asks for a payment page, remembers it so the licence can be claimed, and returns the address to open. */
    internal fun beginCheckout(plan: String): String? {
        if (plan !in PlanInfo.IDS) return null
        val body = buildJsonObject { put("product", "tom"); put("plan", plan); put("success_url", RETURN_URL); put("cancel_url", RETURN_URL) }
        val r = call("POST", "/v1/checkout", null, body)?.takeIf { it.first == 200 } ?: return null
        val o = json(r.second) ?: return null
        val url = o.text("url") ?: return null
        val session = o.text("session_id") ?: return null
        // Only ever send the person to Stripe's own pages, whatever the answer said.
        val u = try { URI(url) } catch (_: Exception) { return null }
        if (u.scheme != "https" || u.rawUserInfo != null || u.port != -1 || u.host !in STRIPE) return null
        save { it.copy(session = session, started = now()) }
        return url
    }

    internal fun claimPending(): Outcome {
        val s = synchronized(lock) { saved }
        val session = s.session ?: return Outcome.Nothing
        if (now() - s.started > CLAIM_FOR) { save { it.copy(session = null) }; return Outcome.Nothing }
        return claim("session_id", session)
    }
    private fun claim(kind: String, value: String): Outcome {
        val body = buildJsonObject { put(kind, value); put("app", License.APP); put("install_id", installId()); put("label", "Tom") }
        val r = call("POST", "/v1/claim", null, body) ?: return Outcome.Offline
        return when (r.first) {
            200 -> if (json(r.second)?.text("licence")?.let(::accept) == true) Outcome.Active else Outcome.Invalid
            202 -> Outcome.Pending
            400, 403, 404 -> {
                if (kind == "session_id" && json(r.second)?.text("error") == "unknown_session") save { if (it.session == value) it.copy(session = null) else it }
                Outcome.Invalid
            }
            else -> Outcome.Offline
        }
    }
    private fun installId(): String {
        synchronized(lock) { saved.installId }?.let { return it }
        val id = ByteArray(16).also { SecureRandom().nextBytes(it) }.joinToString("") { "%02x".format(it) }
        save { it.copy(installId = id) }
        return id
    }

    /**
     * Turns on Tom Plus from what the person has: a key (`TOM1.…`, checked here, offline), a purchase's session id
     * (`cs_…`) or a one-time code. With nothing typed it checks the stored key and any purchase waiting.
     */
    internal fun restore(input: String): Outcome {
        val t = input.trim()
        if (t.isEmpty()) { val claimed = maintain(); return if (isUnlocked) Outcome.Active else claimed }
        if (t.startsWith(License.PREFIX) && '.' in t) { if (!accept(t)) return Outcome.Invalid; refreshIfDue(); return Outcome.Active }
        if (t.length > 200 || t.any { it <= ' ' || it > '~' }) return Outcome.Invalid
        return claim(if (t.startsWith("cs_")) "session_id" else "code", t)
    }

    companion object {
        /** Where Stripe's page sends the browser afterwards. The app claims by itself, so the page needs to do nothing. */
        const val RETURN_URL = "https://wemiller.com/tools/tom/"
        private val STRIPE = setOf("checkout.stripe.com", "billing.stripe.com")
        private const val REFRESH_BEFORE = 7L * 24 * 3600
        private const val CLAIM_FOR = 7L * 24 * 3600
        private const val IDLE = 30 * 60 * 1000L
    }
}
