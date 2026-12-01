package com.macksie.app.shop

import com.macksie.app.data.parseMemberStanding
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Shops' wire, held to PULSE.md §6's exact shapes: listings,
 * keepings, browsed shops, orders, announcements, the Pulse
 * merge, price words, and follow-name shaping — plus the /me
 * warning + demotion standing the centre face reads.
 */
class ShopWireTest {

    @Test
    fun priceWordsSpeakPlainly() {
        assertEquals("Free — a gift", ShopWords.priceWords(0))
        assertEquals("$0.01", ShopWords.priceWords(1))
        assertEquals("$0.50", ShopWords.priceWords(50))
        assertEquals("$12.99", ShopWords.priceWords(1299))
        assertEquals("$1000.00", ShopWords.priceWords(100_000))
    }

    @Test
    fun followNamesShapeByHouse() {
        assertEquals("knight", ShopWords.followName("knight", troll = false))
        assertEquals("troll:bramble", ShopWords.followName("bramble", troll = true))
    }

    @Test
    fun listingParsesTheSpecShape() {
        val listing = ShopWire.parseListing(
            JSONObject(
                """{"id":"l-1","title":"Oak stool","words":"Turned by hand.",
                   "price_cents":4500,"kind":"thing"}""",
            ),
        )
        assertEquals("l-1", listing.id)
        assertEquals("Oak stool", listing.title)
        assertEquals(4500L, listing.priceCents)
        assertEquals("thing", listing.kind)
        assertNull(listing.printful)
        assertEquals("$45.00", ShopWords.priceWords(listing.priceCents))
    }

    @Test
    fun keepingParsesFromMeWithThePrivateNote() {
        val keeping = ShopWire.parseKeeping(
            JSONObject(
                """{"sign":"Knight's Shelf","open":true,"listings":[
                   {"id":"p-1","title":"The shirt","words":"Heavy cotton.",
                    "price_cents":2500,"kind":"print","printful":"Printful: Macksie Tee"}]}""",
            ),
        )!!
        assertEquals("Knight's Shelf", keeping.sign)
        assertTrue(keeping.open)
        assertEquals(1, keeping.listings.size)
        assertEquals("print", keeping.listings[0].kind)
        assertEquals("Printful: Macksie Tee", keeping.listings[0].printful)
        // The keeping writes back in the spec's shape, note and all.
        val written = keeping.toJson()
        assertEquals(
            "Printful: Macksie Tee",
            written.getJSONArray("listings").getJSONObject(0).getString("printful"),
        )
        assertNull(ShopWire.parseKeeping(null))
    }

    @Test
    fun memberShopsParseFromABareArray() {
        val (root, bare) = ShopWire.splitRoot(
            """[{"member":"dame","sign":"Dame's Makings","listings":[
                {"id":"m-1","title":"Mending","words":"By the hour.",
                 "price_cents":0,"kind":"making"}]}]""",
        )
        assertNull(root)
        val shops = ShopWire.parseShopList(root, bare, troll = false)
        assertEquals(1, shops.size)
        assertEquals("dame", shops[0].owner)
        assertTrue(shops[0].open)
        assertFalse(shops[0].troll)
        assertEquals("Free — a gift", ShopWords.priceWords(shops[0].listings[0].priceCents))
    }

    @Test
    fun trollShopsParseFlatAndNested() {
        val flat = ShopWire.parseShopView(
            JSONObject(
                """{"mask":"bramble","sign":"Bramble's Stall","open":true,"listings":[
                   {"id":"t-1","title":"Riddle","words":"Ask.","price_cents":100,
                    "kind":"making","state":"placed"}]}""",
            ),
            troll = true,
        )
        assertEquals("bramble", flat.owner)
        assertTrue(flat.troll)
        assertEquals("placed", flat.listings[0].state)

        val nested = ShopWire.parseShopView(
            JSONObject(
                """{"mask":"fern","shop":{"sign":"Fern's","open":false,"listings":[]}}""",
            ),
            troll = true,
        )
        assertEquals("fern", nested.owner)
        assertEquals("Fern's", nested.sign)
        assertFalse(nested.open)
    }

    @Test
    fun trollKeepingParsesTheCourtsMarks() {
        // The keeper's own view from GET /api/v1/trolls/me: the
        // shop rides the `shop` key, each listing carrying its
        // state and the Table's attribution — the exact body the
        // integrated wire proof read off the built entrance.
        val keeping = ShopWire.parseKeeping(
            JSONObject(
                """{"sign":"Bramble's Burrow","open":true,"listings":[
                   {"id":"hat-1","title":"A Pointy Hat","words":"Slightly haunted.",
                    "price_cents":1500,"kind":"thing","state":"placed",
                    "placedBy":"knight","placedAt":"2026-11-29T22:16:37.000Z",
                    "refusedBy":null,"refusedAt":null},
                   {"id":"jam-1","title":"Bridge Jam","words":"Do not ask.",
                    "price_cents":0,"kind":"making","state":"refused",
                    "placedBy":null,"placedAt":null,
                    "refusedBy":"dame","refusedAt":"2026-11-29T22:17:01.000Z"},
                   {"id":"new-1","title":"Fresh Ware","words":"",
                    "price_cents":250,"kind":"thing","state":"held",
                    "placedBy":null,"refusedBy":null}]}""",
            ),
        )
        assertEquals("Bramble's Burrow", keeping?.sign)
        assertEquals(true, keeping?.open)
        assertEquals(3, keeping?.listings?.size)
        assertEquals("placed", keeping?.listings?.get(0)?.state)
        assertEquals("knight", keeping?.listings?.get(0)?.placedBy)
        assertEquals(null, keeping?.listings?.get(0)?.refusedBy)
        assertEquals("refused", keeping?.listings?.get(1)?.state)
        assertEquals("dame", keeping?.listings?.get(1)?.refusedBy)
        assertEquals("held", keeping?.listings?.get(2)?.state)
        // The save shape never writes the court's marks back:
        // the server owns state, the keeper owns the ware.
        val written = keeping!!.listings[0].toJson()
        assertFalse(written.has("state"))
        assertFalse(written.has("placedBy"))
    }

    @Test
    fun ordersParseBothBooks() {
        val orders = ShopWire.parseOrders(
            JSONObject(
                """{"orders_in":[{"id":"o-1","shop":"knight","listing_id":"l-1",
                    "title":"Oak stool","price_cents":4500,"buyer":"dame",
                    "words":"The tall one, please.","state":"asked","at":1733000000}],
                   "orders_out":[{"id":"o-2","shop":"dame","listing_id":"m-1",
                    "title":"Mending","price_cents":0,"buyer":"knight",
                    "words":"","state":"agreed","at":1733000100}]}""",
            ),
        )
        assertEquals(1, orders.ordersIn.size)
        assertEquals("dame", orders.ordersIn[0].buyer)
        assertEquals("asked", orders.ordersIn[0].state)
        assertEquals(1733000000L, orders.ordersIn[0].at)
        assertEquals(1, orders.ordersOut.size)
        assertEquals("agreed", orders.ordersOut[0].state)
        assertTrue(ShopWords.orderStateWords("asked").startsWith("Asked"))
    }

    @Test
    fun announcementsParseAndTheRiverMergesNewestFirst() {
        val core = ShopWire.parseAnnouncements(
            JSONObject(
                """{"announcements":[
                   {"id":"a-1","shop":"dame","title":"Restock","words":"Stools again.",
                    "listing_id":"l-1","at":1733000200},
                   {"id":"a-2","shop":"knight","title":"New","words":"",
                    "listing_id":null,"at":1733000000}]}""",
            ),
            null,
            trollHint = false,
        )
        assertEquals(2, core.size)
        assertNull(core[1].listingId)

        val entrance = ShopWire.parseAnnouncements(
            null,
            JSONArray(
                """[{"id":"e-1","mask":"bramble","title":"Stall news","words":"Open.",
                    "at":"2024-12-01T00:00:00Z"},
                   {"id":"e-2","mask":"fern","title":"Unfollowed","words":"Never renders.",
                    "at":1733000300}]""",
            ),
            trollHint = true,
        )
        assertEquals("troll:bramble", entrance[0].shop)
        assertTrue(entrance[0].troll)
        assertTrue(entrance[0].atSort > 0)

        val river = ShopWire.mergePulse(
            core,
            entrance,
            follows = setOf("dame", "knight", "troll:bramble"),
        )
        // fern is unfollowed: never renders. The rest stand newest first
        // (e-1's ISO instant, 2024-12-01T00:00:00Z = 1733011200, is newest).
        assertEquals(listOf("e-1", "a-1", "a-2"), river.map { it.id })
        assertEquals(river.map { it.atSort }, river.map { it.atSort }.sortedDescending())
    }

    @Test
    fun standingParsesWarningAndDemotion() {
        val (warning, demotion) = parseMemberStanding(
            JSONObject(
                """{"warning":{"case_id":7,"at":1733000000},
                   "demotion":{"case_id":9,"warning_case_id":7,"at":1733000500}}""",
            ),
        )
        assertEquals(7L, warning!!.caseId)
        assertEquals("1733000000", warning.atText)
        assertEquals(9L, demotion!!.caseId)
        assertEquals(7L, demotion.warningCaseId)

        val (noWarning, noDemotion) = parseMemberStanding(
            JSONObject("""{"warning":null,"demotion":null}"""),
        )
        assertNull(noWarning)
        assertNull(noDemotion)

        val (stringWarning, _) = parseMemberStanding(
            JSONObject("""{"warning":{"case_id":3,"at":"2024-12-01"}}"""),
        )
        assertEquals("2024-12-01", stringWarning!!.atText)
    }

    @Test
    fun parsersShrugAtMissingFields() {
        val listing = ShopWire.parseListing(JSONObject("{}"))
        assertEquals("", listing.id)
        assertEquals(0L, listing.priceCents)
        assertEquals("thing", listing.kind)
        val order = ShopWire.parseOrder(JSONObject("{}"))
        assertEquals("asked", order.state)
        assertTrue(ShopWire.parseShopList(null, null, troll = false).isEmpty())
        assertTrue(ShopWire.parseAnnouncements(null, null).isEmpty())
    }
}
