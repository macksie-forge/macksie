package com.macksie.app.shop

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Shops on the home Core (PULSE.md §6): browsing, the
 * keeper's own shop, orders in both directions, follows, and
 * announcements. The member's session names the actor on every
 * road; a refusal arrives in the Core's own plain words and is
 * carried back whole ([ShopFailure]).
 */
class ShopRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) {
    class ShopFailure(message: String) : Exception(message)

    /** Every member's open shop, public view. */
    suspend fun shops(): List<ShopView> {
        val (root, bare) = ShopWire.splitRoot(requestText("GET", "/api/v1/shops", null))
        return ShopWire.parseShopList(root, bare, troll = false)
    }

    /** One member's shop (open or shuttered), by name. */
    suspend fun shop(member: String): ShopView? {
        val encoded = URLEncoder.encode(member, "UTF-8")
        val (root, bare) = ShopWire.splitRoot(
            requestText("GET", "/api/v1/shops?member=$encoded", null),
        )
        if (bare != null && bare.length() > 0) {
            return bare.optJSONObject(0)?.let { ShopWire.parseShopView(it, troll = false) }
        }
        val json = root ?: return null
        // The answer may be the shop itself, or the shop under `shop`.
        val view = ShopWire.parseShopView(json, troll = false, defaultOpen = false)
        return if (view.owner.isBlank() && view.sign.isBlank() && view.listings.isEmpty()) null else view
    }

    /** Set the keeper's whole shop down at once — the Core
     *  validates it whole, and a refusal writes nothing. A null
     *  shop clears the keeping. */
    suspend fun saveShop(keeping: ShopKeeping?) {
        val payload = JSONObject()
        if (keeping == null) payload.put("shop", JSONObject.NULL)
        else payload.put("shop", keeping.toJson())
        requestText("POST", "/api/v1/accounts/shop", payload)
    }

    /** Ask for a listing, with words of your own. The answer is
     *  the order as the Core wrote it. */
    suspend fun order(shop: String, listingId: String, words: String): ShopOrder {
        val payload = JSONObject()
            .put("shop", shop)
            .put("listing_id", listingId)
            .put("words", words)
        val (root, _) = ShopWire.splitRoot(requestText("POST", "/api/v1/shops/order", payload))
        val json = root ?: throw ShopFailure("The Core's answer could not be read.")
        val orderJson = json.optJSONObject("order") ?: json
        return ShopWire.parseOrder(orderJson)
    }

    /** The seller answers an ask: agreed | declined | done.
     *  The answer may carry the listing's private printful note
     *  (the seller's fulfillment reminder) — it stands on the
     *  returned order when the Core sends it. */
    suspend fun answerOrder(orderId: String, answer: String): ShopOrder? {
        val payload = JSONObject()
            .put("order_id", orderId)
            .put("answer", answer)
        val (root, _) = ShopWire.splitRoot(
            requestText("POST", "/api/v1/shops/order/answer", payload),
        )
        val json = root ?: return null
        val orderJson = json.optJSONObject("order") ?: json
        if (orderJson.length() == 0) return null
        return ShopWire.parseOrder(orderJson)
    }

    /** The keeper's two order books, newest first. */
    suspend fun mine(): ShopOrders {
        val (root, _) = ShopWire.splitRoot(requestText("GET", "/api/v1/shops/mine", null))
        return ShopWire.parseOrders(root ?: JSONObject())
    }

    /** Set the member's whole follow list down at once. */
    suspend fun saveFollows(follows: List<String>) {
        val payload = JSONObject().put("follows", JSONArray(follows))
        requestText("POST", "/api/v1/accounts/pulse-follows", payload)
    }

    /** Speak to my followers: an announcement from my own open
     *  shop. */
    suspend fun announce(title: String, words: String, listingId: String?): ShopAnnouncement {
        val payload = JSONObject()
            .put("title", title)
            .put("words", words)
        if (listingId != null) payload.put("listing_id", listingId)
        val (root, _) = ShopWire.splitRoot(
            requestText("POST", "/api/v1/shops/announce", payload),
        )
        val json = root ?: throw ShopFailure("The Core's answer could not be read.")
        val announcementJson = json.optJSONObject("announcement") ?: json
        return ShopWire.parseAnnouncement(announcementJson, trollHint = false)
    }

    /** The Core's river: announcements from followed member
     *  shops, newest first (the Core filters; ≤100). */
    suspend fun pulse(): List<ShopAnnouncement> {
        val (root, bare) = ShopWire.splitRoot(requestText("GET", "/api/v1/pulse", null))
        return ShopWire.parseAnnouncements(root, bare, trollHint = false)
    }

    private suspend fun requestText(method: String, path: String, payload: JSONObject?): String {
        val session = sessionManager.current()
            ?: throw ShopFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty("Authorization", "Bearer ${session.tokens.accessToken}")
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use {
                        it.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw ShopFailure(message)
                }
                text.ifBlank { "{}" }
            } finally {
                connection.disconnect()
            }
        }
    }
}

/**
 * The troll shops, read on the porch: the entrance's public
 * roads, anonymously — the same client shape as the porch's
 * other reading rooms (no session, no key; public life only,
 * placed listings only). Orders on troll listings ride no rail
 * in v1 (PULSE.md §6): a stall at a fair takes asks by mail.
 */
class TrollShopRepository(
    private val baseUrl: String,
) {
    class TrollShopFailure(message: String) : Exception(message)

    /** Every open troll shop, placed listings only. */
    suspend fun shops(): List<ShopView> {
        val (root, bare) = ShopWire.splitRoot(getText("/api/v1/trolls/shops"))
        return ShopWire.parseShopList(root, bare, troll = true)
    }

    /** One troll shop by its mask. */
    suspend fun shop(mask: String): ShopView? {
        val encoded = URLEncoder.encode(mask, "UTF-8")
        val (root, bare) = ShopWire.splitRoot(getText("/api/v1/trolls/shop?mask=$encoded"))
        if (bare != null && bare.length() > 0) {
            return bare.optJSONObject(0)?.let { ShopWire.parseShopView(it, troll = true) }
        }
        val json = root ?: return null
        val view = ShopWire.parseShopView(json, troll = true, defaultOpen = false)
        return if (view.owner.isBlank() && view.sign.isBlank() && view.listings.isEmpty()) null else view
    }

    /** The entrance's public river: placed announcements,
     *  newest first (≤100). Filtering to one reader's follows
     *  is the reader's work (see ShopWire.mergePulse). */
    suspend fun pulse(): List<ShopAnnouncement> {
        val (root, bare) = ShopWire.splitRoot(getText("/api/v1/trolls/pulse"))
        return ShopWire.parseAnnouncements(root, bare, trollHint = true)
    }

    /** An anonymous GET — the porch's own hand, asking for
     *  nothing and offering nothing. */
    private suspend fun getText(path: String): String = withContext(Dispatchers.IO) {
        val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
        try {
            connection.requestMethod = "GET"
            connection.connectTimeout = 10_000
            connection.readTimeout = 15_000
            connection.setRequestProperty("Accept", "application/json")
            val code = connection.responseCode
            val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                ?.bufferedReader()?.readText().orEmpty()
            if (code !in 200..299) {
                val message = runCatching { JSONObject(text).optString("error") }
                    .getOrNull()?.takeIf { it.isNotBlank() }
                    ?: "The entrance answered $code."
                throw TrollShopFailure(message)
            }
            text.ifBlank { "{}" }
        } catch (e: java.io.IOException) {
            throw TrollShopFailure("The road to the entrance is closed just now.")
        } finally {
            connection.disconnect()
        }
    }
}
