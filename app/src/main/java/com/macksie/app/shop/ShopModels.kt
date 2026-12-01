package com.macksie.app.shop

import org.json.JSONArray
import org.json.JSONObject

/**
 * The Shops' wire shapes (PULSE.md §6), parsed null-tolerantly:
 * the Core and the entrance were built in parallel to the same
 * spec, so every parser here takes the spec's shape first and
 * shrugs at the rest — a missing field is an empty one, never a
 * crash. Where a server disagrees with the spec, its answer
 * still parses.
 */

/** One listing on a shop's shelf. [printful] is the seller's
 *  private fulfillment note — it only ever appears on the
 *  keeper's own view and on the seller's order answer, never on
 *  a public shelf. [state] is the entrance's placement word for
 *  a troll listing (held | placed | refused); member listings
 *  carry none. */
data class ShopListing(
    val id: String,
    val title: String,
    val words: String,
    val priceCents: Long,
    /** thing | making | print */
    val kind: String,
    val printful: String? = null,
    val state: String? = null,
    /** The Table's attribution on a troll listing, read on the
     *  keeper's own view only (placedBy on a placing, refusedBy
     *  on a refusal); the public shelf never carries them. */
    val placedBy: String? = null,
    val refusedBy: String? = null,
) {
    fun toJson(): JSONObject {
        val json = JSONObject()
            .put("id", id)
            .put("title", title)
            .put("words", words)
            .put("price_cents", priceCents)
            .put("kind", kind)
        if (printful != null) json.put("printful", printful)
        return json
    }
}

/** A keeper's whole shop, as it rests on their account. */
data class ShopKeeping(
    val sign: String,
    val open: Boolean,
    val listings: List<ShopListing>,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("sign", sign)
        .put("open", open)
        .put("listings", JSONArray().apply { listings.forEach { put(it.toJson()) } })
}

/** A shop as the world browses it. [owner] is the member's name
 *  for a Core shop, the mask for a troll shop ([troll] true). */
data class ShopView(
    val owner: String,
    val sign: String,
    val open: Boolean,
    val listings: List<ShopListing>,
    val troll: Boolean,
)

/** One ask and its answer. States, in the Core's words:
 *  asked → agreed | declined; agreed → done. */
data class ShopOrder(
    val id: String,
    val shop: String,
    val listingId: String,
    val title: String,
    val priceCents: Long,
    val buyer: String,
    val words: String,
    val state: String,
    val at: Long,
    /** The seller's private fulfillment note, carried only on
     *  the seller's own answer — their reminder to fulfill. */
    val printful: String? = null,
)

/** The keeper's two order books (GET /shops/mine), newest first. */
data class ShopOrders(
    val ordersIn: List<ShopOrder>,
    val ordersOut: List<ShopOrder>,
)

/** One announcement on the Pulse river. [atSort] is the ordering
 *  key (unix seconds when the server gave a number; a parsed
 *  instant when it gave a string; 0 when it gave neither) and
 *  [atText] the server's own word for the moment, when it gave
 *  one the phone should simply show. */
data class ShopAnnouncement(
    val id: String,
    /** The shop's follow-name: a member name, or troll:<mask>. */
    val shop: String,
    val title: String,
    val words: String,
    val listingId: String?,
    val atSort: Long,
    val atText: String?,
    val troll: Boolean,
)

/** Plain words for the shop machinery: prices, follow names,
 *  order states. Pure, so the suites can hold them to the spec. */
object ShopWords {

    /** The price in plain words: a gift says so; anything else
     *  is dollars and cents, the seller's own figure. */
    fun priceWords(priceCents: Long): String {
        if (priceCents <= 0L) return "Free — a gift"
        val dollars = priceCents / 100
        val cents = (priceCents % 100).toInt()
        return "$" + dollars + "." + cents.toString().padStart(2, '0')
    }

    /** How a shop is followed: a member by their name, a troll
     *  shop by troll:<mask> (PULSE.md §6). */
    fun followName(owner: String, troll: Boolean): String =
        if (troll) "troll:$owner" else owner

    /** An order's state in plain words, for the buyer's book. */
    fun orderStateWords(state: String): String = when (state) {
        "asked" -> "Asked — waiting for the keeper's answer."
        "agreed" -> "Agreed — payment is between you and the keeper, directly; the kingdom never touches the money."
        "declined" -> "Declined by the keeper."
        "done" -> "Done."
        else -> state
    }
}

object ShopWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun optStr(json: JSONObject, vararg names: String): String? =
        str(json, *names).ifBlank { null }

    /** A moment as the servers speak it: a number is unix
     *  seconds (or millis, when it is plainly that big); a
     *  string is kept whole for showing and parsed for sorting
     *  when it is an ISO instant. */
    fun parseAt(json: JSONObject, vararg names: String): Pair<Long, String?> {
        for (name in names) {
            if (json.isNull(name)) continue
            val raw = json.opt(name) ?: continue
            when (raw) {
                is Number -> {
                    val value = raw.toLong()
                    return (if (value > 10_000_000_000L) value / 1000 else value) to null
                }
                is String -> if (raw.isNotBlank()) {
                    val sort = runCatching {
                        java.time.Instant.parse(raw).epochSecond
                    }.getOrNull() ?: raw.toLongOrNull() ?: 0L
                    return sort to raw
                }
            }
        }
        return 0L to null
    }

    fun parseListing(json: JSONObject): ShopListing {
        val price = when {
            !json.isNull("price_cents") -> json.optLong("price_cents")
            !json.isNull("priceCents") -> json.optLong("priceCents")
            !json.isNull("price") -> json.optLong("price")
            else -> 0L
        }
        return ShopListing(
            id = str(json, "id"),
            title = str(json, "title"),
            words = str(json, "words", "body", "description"),
            priceCents = price,
            kind = str(json, "kind").ifBlank { "thing" },
            printful = optStr(json, "printful", "printful_note"),
            state = optStr(json, "state"),
            placedBy = optStr(json, "placedBy"),
            refusedBy = optStr(json, "refusedBy"),
        )
    }

    fun parseListings(array: JSONArray?): List<ShopListing> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseListing(it) }
        }
    }

    /** The keeper's own shop, from /me's `shop` field or the
     *  accounts/shop answer. Null when no shop stands. */
    fun parseKeeping(json: JSONObject?): ShopKeeping? {
        if (json == null) return null
        return ShopKeeping(
            sign = str(json, "sign", "name"),
            open = when {
                !json.isNull("open") -> json.optBoolean("open")
                !json.isNull("is_open") -> json.optBoolean("is_open")
                else -> false
            },
            listings = parseListings(json.optJSONArray("listings")),
        )
    }

    /** One browsed shop. Member shape: {member, sign, listings};
     *  troll shape: {mask, sign, listings} or the keeping nested
     *  under `shop`. [defaultOpen] is what a listing of open
     *  shops implies when the word itself is absent. */
    fun parseShopView(json: JSONObject, troll: Boolean, defaultOpen: Boolean = true): ShopView {
        val inner = json.optJSONObject("shop") ?: json
        val owner = if (troll) {
            str(json, "mask", "member", "owner", "name")
                .ifBlank { str(inner, "mask", "owner", "name") }
        } else {
            str(json, "member", "owner", "name")
                .ifBlank { str(inner, "member", "owner", "name") }
        }
        val open = when {
            !inner.isNull("open") -> inner.optBoolean("open")
            !json.isNull("open") -> json.optBoolean("open")
            else -> defaultOpen
        }
        return ShopView(
            owner = owner,
            sign = str(inner, "sign", "name"),
            open = open,
            listings = parseListings(inner.optJSONArray("listings")),
            troll = troll,
        )
    }

    /** A whole shelf answer: a bare array, or an object holding
     *  the array under `shops`. */
    fun parseShopList(root: JSONObject?, bare: JSONArray?, troll: Boolean): List<ShopView> {
        val array = bare ?: root?.optJSONArray("shops") ?: root?.optJSONArray("list")
            ?: return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseShopView(it, troll) }
        }
    }

    fun parseOrder(json: JSONObject): ShopOrder {
        val (at, _) = parseAt(json, "at", "created_at")
        return ShopOrder(
            id = str(json, "id", "order_id"),
            shop = str(json, "shop", "seller", "owner"),
            listingId = str(json, "listing_id", "listingId", "listing"),
            title = str(json, "title"),
            priceCents = if (!json.isNull("price_cents")) json.optLong("price_cents")
                else json.optLong("priceCents"),
            buyer = str(json, "buyer", "from"),
            words = str(json, "words", "body"),
            state = str(json, "state", "status").ifBlank { "asked" },
            at = at,
            printful = optStr(json, "printful", "printful_note"),
        )
    }

    fun parseOrders(root: JSONObject): ShopOrders {
        fun orders(vararg names: String): List<ShopOrder> {
            for (name in names) {
                val array = root.optJSONArray(name) ?: continue
                return (0 until array.length()).mapNotNull { index ->
                    array.optJSONObject(index)?.let { parseOrder(it) }
                }
            }
            return emptyList()
        }
        return ShopOrders(
            ordersIn = orders("orders_in", "ordersIn", "in"),
            ordersOut = orders("orders_out", "ordersOut", "out"),
        )
    }

    /** One announcement. Core shape: {id, shop, title, words,
     *  listing_id, at}; the entrance's may name its shop by mask
     *  instead — either way the follow-name is what stands. */
    fun parseAnnouncement(json: JSONObject, trollHint: Boolean? = null): ShopAnnouncement {
        val (atSort, atText) = parseAt(json, "at", "created_at")
        val rawShop = str(json, "shop", "owner")
        val mask = str(json, "mask")
        val troll = trollHint ?: (mask.isNotBlank() || rawShop.startsWith("troll:"))
        val shop = when {
            rawShop.startsWith("troll:") -> rawShop
            troll && mask.isNotBlank() -> "troll:$mask"
            troll && rawShop.isNotBlank() -> "troll:$rawShop"
            else -> rawShop
        }
        val id = when {
            !json.isNull("id") -> json.optString("id")
            !json.isNull("announcement_id") -> json.optString("announcement_id")
            else -> ""
        }
        return ShopAnnouncement(
            id = id,
            shop = shop,
            title = str(json, "title"),
            words = str(json, "words", "body"),
            listingId = optStr(json, "listing_id", "listingId"),
            atSort = atSort,
            atText = atText,
            troll = troll,
        )
    }

    fun parseAnnouncements(root: JSONObject?, bare: JSONArray?, trollHint: Boolean? = null): List<ShopAnnouncement> {
        val array = bare ?: root?.optJSONArray("announcements") ?: root?.optJSONArray("pulse")
            ?: return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseAnnouncement(it, trollHint) }
        }
    }

    /** The river: every followed shop's announcements, newest
     *  first. The Core's own /pulse is already filtered by the
     *  Core; the entrance's public river is filtered HERE, to
     *  the member's follows — an unfollowed shop never renders. */
    fun mergePulse(
        core: List<ShopAnnouncement>,
        entrance: List<ShopAnnouncement>,
        follows: Set<String>,
    ): List<ShopAnnouncement> =
        (core + entrance.filter { it.shop in follows })
            .sortedByDescending { it.atSort }

    /** A JSON answer that may be a bare array or an object. */
    fun splitRoot(text: String): Pair<JSONObject?, JSONArray?> {
        val trimmed = text.trim()
        return when {
            trimmed.startsWith("[") -> null to JSONArray(trimmed)
            trimmed.startsWith("{") -> JSONObject(trimmed) to null
            else -> JSONObject() to null
        }
    }
}
