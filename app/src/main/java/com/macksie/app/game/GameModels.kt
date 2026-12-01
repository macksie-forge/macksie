package com.macksie.app.game

import org.json.JSONObject

/**
 * The Field's wire shapes (GPS-GAME.md), parsed null-tolerantly
 * from the Core's answers exactly as it shapes them. The near
 * stone carries no note and no planter — the Core's `StoneNear`
 * has no such fields, so neither does this.
 */

/** A fix the phone offers the game: where, how sure, when
 *  (unix seconds). */
data class GameFix(
    val lat: Double,
    val lon: Double,
    val accuracyM: Double,
    val atSeconds: Long,
) {
    fun toJson(): JSONObject = JSONObject()
        .put("lat", lat)
        .put("lon", lon)
        .put("accuracy_m", accuracyM)
        .put("at", atSeconds)
}

/** A stone standing in the world, as the map may show it. */
data class StoneNear(
    val id: String,
    val kind: String,
    val lat: Double,
    val lon: Double,
    val plantedAt: Long,
    val expiresAt: Long,
    val mine: Boolean,
    val distanceM: Double,
)

/** A stone's whole record — the member's own standing stones
 *  and gift history (planted / received). Taken and faded
 *  records carry no coordinates; the Core dropped them. */
data class Stone(
    val id: String,
    val planter: String,
    val kind: String,
    val note: String,
    val lat: Double?,
    val lon: Double?,
    val plantedAt: Long,
    val expiresAt: Long,
    val state: String,
    val openedBy: String?,
)

/** What the compass may say (GPS-GAME.md §2). While it waits,
 *  there is no bearing — the Core sends none, and this model
 *  keeps none. */
data class Compass(
    val bearingDeg: Double?,
    val band: String,
    val distanceM: Long?,
    val ownFresh: Boolean,
    val partnerFresh: Boolean,
)

data class RvView(
    val standing: String,
    val partner: String?,
    val expiresAt: Long?,
    val endsAt: Long?,
    val ended: String?,
    val compass: Compass?,
)

/** The member's whole standing in the Field (GET /game/mine). */
data class GameMine(
    val sharing: Boolean,
    val pouch: Int,
    val standing: List<Stone>,
    val planted: List<Stone>,
    val received: List<Stone>,
    val partners: List<String>,
    val rendezvous: RvView,
)

/** A flower: a bloomed cell's centre. Nothing else is ever
 *  said about a cell. */
data class Flower(val lat: Double, val lon: Double)

object GameWire {

    fun parseStone(json: JSONObject): Stone = Stone(
        id = json.getString("id"),
        planter = json.optString("planter"),
        kind = json.optString("kind"),
        note = json.optString("note"),
        lat = if (json.isNull("lat")) null else json.optDouble("lat"),
        lon = if (json.isNull("lon")) null else json.optDouble("lon"),
        plantedAt = json.optLong("planted_at"),
        expiresAt = json.optLong("expires_at"),
        state = json.optString("state"),
        openedBy = if (json.isNull("opened_by")) null else json.optString("opened_by"),
    )

    fun parseStoneNear(json: JSONObject): StoneNear = StoneNear(
        id = json.getString("id"),
        kind = json.optString("kind"),
        lat = json.getDouble("lat"),
        lon = json.getDouble("lon"),
        plantedAt = json.optLong("planted_at"),
        expiresAt = json.optLong("expires_at"),
        mine = json.optBoolean("mine"),
        distanceM = json.optDouble("distance_m"),
    )

    fun parseCompass(json: JSONObject?): Compass? {
        if (json == null) return null
        return Compass(
            bearingDeg = if (json.isNull("bearing_deg")) null else json.optDouble("bearing_deg"),
            band = json.optString("band"),
            distanceM = if (json.isNull("distance_m")) null else json.optLong("distance_m"),
            ownFresh = json.optBoolean("own_fresh"),
            partnerFresh = json.optBoolean("partner_fresh"),
        )
    }

    fun parseRv(json: JSONObject?): RvView {
        if (json == null) {
            return RvView("none", null, null, null, null, null)
        }
        return RvView(
            standing = json.optString("standing", "none"),
            partner = if (json.isNull("partner")) null else json.optString("partner"),
            expiresAt = if (json.isNull("expires_at")) null else json.optLong("expires_at"),
            endsAt = if (json.isNull("ends_at")) null else json.optLong("ends_at"),
            ended = if (json.isNull("ended")) null else json.optString("ended"),
            compass = parseCompass(json.optJSONObject("compass")),
        )
    }

    fun parseMine(json: JSONObject): GameMine {
        fun stones(name: String): List<Stone> {
            val array = json.optJSONArray(name) ?: return emptyList()
            return (0 until array.length()).map { parseStone(array.getJSONObject(it)) }
        }
        val partnersArray = json.optJSONArray("partners")
        return GameMine(
            sharing = json.optBoolean("sharing"),
            pouch = json.optInt("pouch"),
            standing = stones("standing"),
            planted = stones("planted"),
            received = stones("received"),
            partners = if (partnersArray == null) emptyList()
            else (0 until partnersArray.length()).map { partnersArray.getString(it) },
            rendezvous = parseRv(json.optJSONObject("rendezvous")),
        )
    }
}
