package com.macksie.app.lantern

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** Lantern's pure heart: the ranking, the search wiring the audit
 *  found, and the Tor rules — pinned, including the honest
 *  transport gap. No fake Tor. */
class LanternLogicTest {

    @Test
    fun bareWordsAreSearchHostShapedIsAddress() {
        assertTrue(LanternLogic.normalizeInput("hello world") is LanternLogic.Input.Search)
        val url = LanternLogic.normalizeInput("example.org/page")
        assertTrue(url is LanternLogic.Input.Url)
        assertEquals("https://example.org/page", (url as LanternLogic.Input.Url).url)
        assertTrue(LanternLogic.normalizeInput("  ") is LanternLogic.Input.Empty)
    }

    @Test
    fun defaultSearchIsMacksieSearch() {
        val plan = LanternLogic.planOpen("crestview bakery", torMode = false)
        assertEquals(LanternLogic.How.MACKSIE_SEARCH, plan.chosen)
        assertEquals("crestview bakery", plan.searchQuery)
    }

    @Test
    fun rankingOrderNativeThenOptInStreamThenProxy() {
        val plan = LanternLogic.planOpen("https://example.org/page", torMode = false, remoteOptIn = true)
        assertEquals(
            listOf(LanternLogic.How.NATIVE_WINDOW, LanternLogic.How.REMOTE_STREAM, LanternLogic.How.PROXY),
            plan.steps.map { it.how },
        )
        assertEquals(LanternLogic.How.NATIVE_WINDOW, plan.chosen)
    }

    @Test
    fun remoteStreamAbsentUnlessOptedIn() {
        val plan = LanternLogic.planOpen("https://example.org/page", torMode = false)
        assertFalse(plan.steps.any { it.how == LanternLogic.How.REMOTE_STREAM })
    }

    @Test
    fun signedInLookingPageIsNeverOfferedTheProxy() {
        for (url in listOf(
            "https://example.org/account",
            "https://example.org/login",
            "https://example.org/page?token=abc123",
            "https://example.org/oauth/callback?code=xyz",
        )) {
            val plan = LanternLogic.planOpen(url, torMode = false)
            assertFalse(url, plan.steps.any { it.how == LanternLogic.How.PROXY })
            assertTrue(plan.note!!.contains("never proxied"))
        }
    }

    @Test
    fun proxyRoadNamesThatTheCoreProxyIsNotBuiltYet() {
        val plan = LanternLogic.planOpen("https://example.org/public", torMode = false)
        val proxy = plan.steps.single { it.how == LanternLogic.How.PROXY }
        assertFalse(proxy.available)
        assertTrue(proxy.whyUnavailable!!.contains("not built into the Core yet"))
    }

    @Test
    fun onionRefusesOutsideTorMode() {
        val plan = LanternLogic.planOpen("http://abcdef.onion/page", torMode = false)
        assertNull(plan.chosen)
        assertTrue(plan.refused!!.contains("Tor mode"))
    }

    @Test
    fun onionInTorModeIsHeldNotOpenedAndGapIsNamed() {
        val plan = LanternLogic.planOpen("http://abcdef.onion/page", torMode = true)
        assertEquals(LanternLogic.How.TOR_ONION, plan.chosen)
        assertTrue(plan.transportMissing)
        assertFalse(plan.steps.single().available)
    }

    @Test
    fun torWindowNeverFallsBackToDirectForClearnet() {
        val plan = LanternLogic.planOpen("https://example.org/page", torMode = true)
        assertEquals(LanternLogic.How.TOR_CLEARNET, plan.chosen)
        assertTrue(plan.transportMissing)
        assertFalse(plan.steps.any { it.how == LanternLogic.How.NATIVE_WINDOW && it.available })
    }

    @Test
    fun macksieAddressesRefuseTorMode() {
        val plan = LanternLogic.planOpen("https://macksie.com/plaza", torMode = true)
        assertEquals(LanternLogic.How.NATIVE_WINDOW, plan.chosen)
        assertTrue(plan.note!!.contains("never travel over Tor"))
    }

    @Test
    fun torContextCarriesNoMacksieSignIn() {
        val ctx = LanternLogic.torContext()
        assertTrue(ctx.separate)
        assertFalse(ctx.carriesMacksieAuth)
        assertFalse(ctx.cookiesPersist)
    }

    @Test
    fun torModeWordsSearchAhmia() {
        val plan = LanternLogic.planOpen("hidden wiki", torMode = true)
        assertEquals(LanternLogic.How.AHMIA, plan.chosen)
        assertEquals("https://ahmia.fi/search/?q=hidden+wiki", plan.steps.single().url)
    }

    @Test
    fun honestyWordsSayNoTorTransportYet() {
        assertTrue(LanternLogic.TOR_HONESTY.contains("no Tor transport yet"))
        assertTrue(LanternLogic.TOR_HONESTY.contains("carries no Macksie sign-in"))
    }
}
