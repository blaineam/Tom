package com.blainemiller.tom

import com.blainemiller.tom.plus.Ed25519
import com.blainemiller.tom.plus.Licence
import com.blainemiller.tom.plus.License
import com.blainemiller.tom.plus.Net
import com.blainemiller.tom.plus.Outcome
import com.blainemiller.tom.plus.PlanInfo
import com.blainemiller.tom.plus.Revocations
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.TestScope
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.runTest
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.long
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File
import java.security.KeyPairGenerator
import java.security.Signature
import java.util.Base64

/** The licence check against the file every client of the licensing service runs, and Tom Plus against a scripted service. */
@OptIn(ExperimentalCoroutinesApi::class)
class LicenceTest {
    private val vectors = Json.parseToJsonElement(File(System.getProperty("tom.repo") ?: "..", "desktop/tests/data/licence-vectors.json").readText()).jsonObject
    private fun JsonObject.s(k: String) = getValue(k).jsonPrimitive.content
    private fun JsonObject.opt(k: String) = (this[k] as? JsonPrimitive)?.takeIf { it.isString }?.content
    private fun JsonObject.n(k: String) = getValue(k).jsonPrimitive.long
    private fun JsonObject.list(k: String) = (this[k] as? JsonArray).orEmpty().map { it.jsonPrimitive.content }

    @Test fun everySharedLicenceVectorMatches() {
        val cases = vectors.getValue("licences").jsonArray.map { it.jsonObject }
        assertTrue(cases.size >= 30)
        for (c in cases) {
            val name = c.s("name")
            val got = License.verify(c.s("token"), c.n("now"), c.list("keys"), c.list("revoked").toSet(), c.s("prefix"), c.s("product"), c.n("graceSeconds"), c.opt("expectedAccount"))
            val e = c.getValue("expect").jsonObject
            when (e.s("status")) {
                "invalid" -> {
                    val want = when (e.s("reason")) {
                        "malformed" -> License.Problem.Malformed; "signature" -> License.Problem.Signature; "product" -> License.Problem.Product
                        "expired" -> License.Problem.Expired; "revoked" -> License.Problem.Revoked; "account_mismatch" -> License.Problem.AccountMismatch; else -> null
                    }
                    assertEquals(name, License.Result.Invalid(want!!), got)
                }
                else -> {
                    val v = got as? License.Result.Valid ?: throw AssertionError("$name: $got")
                    assertEquals(name, e.s("status") == "grace", v.graceEnds != null)
                    if (v.graceEnds != null) assertEquals(name, e.n("graceEndsAt"), v.graceEnds)
                    e.opt("id")?.let { assertEquals(name, it, v.claims.id) }
                    e.opt("account")?.let { assertEquals(name, it, v.claims.account) }
                    e.opt("holder")?.let { assertEquals(name, it, v.claims.holder) }
                    if (e["features"] != null) assertEquals(name, e.list("features"), v.claims.features)
                }
            }
        }
    }

    @Test fun theSharedRevocationSequenceMatches() {
        val r = vectors.getValue("revocations").jsonObject
        var have = Revocations.NONE
        for (step in r.getValue("steps").jsonArray.map { it.jsonObject }) {
            val next = have.newest(step.s("text"), r.list("keys"), r.s("prefix"))
            assertEquals(step.s("name"), step.s("accepted").toBoolean(), next !== have)
            have = next
            assertEquals(step.s("name"), step.list("ids").toSet(), have.ids)
            assertEquals(step.s("name"), step.n("issued"), have.issued)
        }
    }

    @Test fun theCheckForOlderPhonesAgreesWithThePlatforms() {
        val (pub, sign) = signer()
        val raw = License.strictB64(pub)!!
        for (i in 0 until 8) {
            val m = "message $i".toByteArray(); val s = sign(m)
            assertTrue(Ed25519.verifyPure(raw, m, s)); assertEquals(true, Ed25519.verifyPlatform(raw, m, s))
            s[i * 7] = (s[i * 7].toInt() xor 1).toByte()
            assertFalse(Ed25519.verifyPure(raw, m, s))
        }
    }

    @Test fun theBuildCarriesTheServicesAddressAndKeys() {
        assertTrue(BuildConfig.LICENSING_URL.startsWith("https://licensed"))
        assertTrue(BuildConfig.LICENSING_KEYS.isNotEmpty() && BuildConfig.LICENSING_KEYS.all { License.strictB64(it)?.size == 32 })
    }

    // ── a scripted service ────────────────────────────────────────────────────────────────────────────

    private fun signer(): Pair<String, (ByteArray) -> ByteArray> {
        val kp = KeyPairGenerator.getInstance("Ed25519").generateKeyPair()
        val pub = Base64.getUrlEncoder().withoutPadding().encodeToString(kp.public.encoded.takeLast(32).toByteArray())
        return pub to { m -> Signature.getInstance("Ed25519").run { initSign(kp.private); update(m); sign() } }
    }
    private val key = signer()
    private fun b64(b: ByteArray) = Base64.getUrlEncoder().withoutPadding().encodeToString(b)
    private fun sign(prefix: String, body: String): String { val head = prefix + "." + b64(body.toByteArray()); return head + "." + b64(key.second(head.toByteArray())) }
    private fun licence(id: String, exp: Long, app: String = "tom-android", feature: String = "plus") =
        sign("TOM1", """{"v":1,"id":"$id","p":"$app","f":["$feature"],"a":"acct_1","iat":$T0,"exp":$exp,"h":"j***@example.com"}""")
    private fun issued(t: String) = """{"licence":"$t"}"""

    /** Answers each path in the order given; anything else is a dead network. */
    private class Script : Net {
        val answers = mutableListOf<Triple<String, Int, String>>()
        val seen = mutableListOf<Triple<String, String?, String?>>()
        fun on(path: String, status: Int, body: String) { answers += Triple(path, status, body) }
        override fun call(method: String, url: String, bearer: String?, body: String?): Pair<Int, String> {
            val path = url.removePrefix("https://svc.test")
            seen += Triple(path, bearer, body)
            val a = answers.firstOrNull { it.first == path } ?: throw java.io.IOException("offline")
            answers.remove(a)
            return a.second to a.third
        }
        fun body(path: String) = Json.parseToJsonElement(seen.last { it.first == path }.third!!).jsonObject
    }
    private val net = Script()
    private var clock = T0
    private val file = File(tempDir(), "plus.json")
    private fun TestScope.open() = Licence(file, "https://svc.test", listOf(key.first), net, StandardTestDispatcher(testScheduler)) { clock }

    @Test fun aPastedKeyIsCheckedOfflineAndSurvivesARestart() = runTest {
        val l = open()
        assertFalse(l.isUnlocked)
        val good = licence("lic_1", 0)
        for (bad in listOf("TOM1.x.y", "hello there", licence("a", 0, app = "tom-linux"), licence("a", 0, feature = "studio"), licence("a", T0 - 8 * DAY), good.dropLast(4) + "AAAA", good.replace("TOM1", "SNP1"))) {
            assertNotEquals(bad, Outcome.Active, l.restore(bad)); assertFalse(l.isUnlocked)
        }
        val calls = net.seen.size
        assertEquals(Outcome.Active, l.restore("  $good\n"))
        assertEquals("a key bought for good needs no network", calls, net.seen.size)
        assertTrue(l.isUnlocked); assertNull(l.state.value.plan!!.until); assertEquals("j***@example.com", l.state.value.plan!!.holder)
        clock = T0 + 4000 * DAY
        val again = open()
        assertTrue(again.isUnlocked); assertEquals(good, again.state.value.plan!!.key)
        again.removeKey()
        assertFalse(again.isUnlocked); assertFalse(open().isUnlocked)
    }

    @Test fun aSubscriptionRefreshesKeepsWorkingOfflineAndThenEnds() = runTest {
        val l = open()
        val first = licence("lic_1", T0 + 14 * DAY)
        assertEquals(Outcome.Active, l.restore(first))
        assertTrue(net.seen.none { "refresh" in it.first })
        clock = T0 + 8 * DAY
        net.on("/v1/licence/refresh", 200, issued(licence("lic_2", T0 + 22 * DAY)))
        l.maintain()
        assertEquals(first, net.seen.first { "refresh" in it.first }.second)
        assertEquals(T0 + 22 * DAY, l.state.value.plan!!.until)
        clock = T0 + 21 * DAY
        net.on("/v1/licence/refresh", 403, """{"error":"not_entitled"}""")
        l.maintain(); assertTrue(l.isUnlocked)
        clock = T0 + 28 * DAY
        l.maintain(); assertTrue("the offline week", l.isUnlocked)
        clock = T0 + 29 * DAY
        assertFalse("and then it stops by itself", l.isUnlocked)
        net.on("/v1/licence/refresh", 200, issued(licence("lic_3", T0 + 43 * DAY)))
        l.maintain(); assertTrue("paying again brings it back", l.isUnlocked)
    }

    @Test fun aSignedRevocationLocksAndAnOlderListDoesNotUndoIt() = runTest {
        val l = open()
        l.restore(licence("lic_9", 0))
        net.on("/v1/revocations/tom", 200, sign("BLPR1", """{"iat":${T0 + 1},"ids":["lic_9"]}"""))
        l.maintain(); assertTrue(l.isUnlocked)
        net.on("/v1/revocations/tom", 200, sign("TOMR1", """{"iat":${T0 + 5},"ids":["lic_9"]}"""))
        l.maintain(); assertFalse(l.isUnlocked)
        net.on("/v1/revocations/tom", 200, sign("TOMR1", """{"iat":${T0 + 4},"ids":[]}"""))
        l.maintain(); assertFalse(l.isUnlocked); assertFalse(open().isUnlocked)
    }

    @Test fun thePlansComeFromTheServiceWithItsPrices() = runTest {
        val l = open()
        l.showPlans(); testScheduler.advanceUntilIdle()
        assertTrue(l.state.value.plansLoaded && l.state.value.plans.isEmpty()); assertEquals(Outcome.Offline.message, l.state.value.message)
        net.on("/v1/plans/tom", 200, """{"plans":[{"plan":"plus-lifetime","price_cents":56700,"currency":"jpy"},{"plan":"other"},{"plan":"plus-yearly","price_cents":1204,"currency":"cad","free_trial_days":7},{"plan":"plus-monthly","price_cents":null,"currency":null,"free_trial_days":null}]}""")
        l.showPlans()
        assertEquals(PlanInfo.IDS, l.state.value.plans.map { it.id })
        assertEquals(listOf(null, "12.04 CAD", "56700 JPY"), l.state.value.plans.map { it.priceText })
        assertEquals(7L, l.state.value.plans[1].trialDays)
    }

    @Test fun buyingOpensStripesPageAndTheLicenceArrivesByItself() = runTest {
        val l = open()
        assertNull(l.beginCheckout("pro"))
        for (bad in listOf("https://checkout.stripe.com.evil.example/x", "http://checkout.stripe.com/x", "https://checkout.stripe.com@evil.example/x", "nonsense")) {
            net.on("/v1/checkout", 200, """{"url":"$bad","session_id":"cs_0"}""")
            assertNull(bad, l.beginCheckout("plus-yearly")); assertFalse(l.state.value.pending)
        }
        net.on("/v1/checkout", 200, """{"url":"https://checkout.stripe.com/c/pay/x","session_id":"cs_1"}""")
        l.buy("plus-yearly")
        assertEquals("https://checkout.stripe.com/c/pay/x", l.state.value.openUrl); assertTrue(l.state.value.pending)
        val asked = net.body("/v1/checkout")
        assertEquals("tom", asked.s("product")); assertEquals("plus-yearly", asked.s("plan"))
        // Android closed the app meanwhile. Not paid yet, then paid.
        val again = open()
        assertTrue(again.state.value.pending)
        net.on("/v1/claim", 202, """{"status":"pending"}""")
        net.on("/v1/claim", 200, issued(licence("lic_5", T0 + 14 * DAY)))
        again.start(backgroundScope)
        testScheduler.runCurrent(); assertFalse(again.isUnlocked)
        advanceTimeBy(6_000); testScheduler.runCurrent()
        assertTrue(again.isUnlocked); assertFalse(again.state.value.pending); assertEquals(Outcome.Active.message, again.state.value.message)
        val claim = net.body("/v1/claim")
        assertEquals("cs_1", claim.s("session_id")); assertEquals("tom-android", claim.s("app")); assertEquals(32, claim.s("install_id").length)
    }

    @Test fun anUnknownOrOldPurchaseIsForgottenAndACodeCanBeTyped() = runTest {
        val l = open()
        fun start(id: String) { net.on("/v1/checkout", 200, """{"url":"https://checkout.stripe.com/c/pay/x","session_id":"$id"}"""); l.beginCheckout("plus-monthly") }
        start("cs_2"); net.on("/v1/claim", 404, """{"error":"unknown_session"}""")
        assertEquals(Outcome.Invalid, l.claimPending()); assertFalse(l.state.value.pending)
        start("cs_3"); clock = T0 + 8 * DAY
        assertEquals(Outcome.Nothing, l.claimPending())
        net.on("/v1/claim", 200, issued(licence("lic_6", 0, app = "tom-windows")))
        assertEquals("another app's licence is refused", Outcome.Invalid, l.restore("ABCD-EFGH"))
        net.on("/v1/claim", 200, issued(licence("lic_7", 0)))
        assertEquals(Outcome.Active, l.restore("cs_typed")); assertEquals("cs_typed", net.body("/v1/claim").s("session_id"))
    }

    @Test fun someoneWhoNeverBoughtCostsTheServiceNothing() = runTest {
        open().start(backgroundScope)
        advanceTimeBy(24 * 3600 * 1000L)
        assertTrue(net.seen.isEmpty())
    }

    @Test fun aDamagedFileMeansNoLicenceNotACrash() = runTest {
        for (t in listOf("", "{", """{"licence":5,"session":[]}""", """{"licence":"TOM1.a.b","revocations":"x"}""")) { file.writeText(t); assertFalse(open().isUnlocked) }
    }

    private companion object { const val T0 = 1_800_000_000L; const val DAY = 86_400L }
}
