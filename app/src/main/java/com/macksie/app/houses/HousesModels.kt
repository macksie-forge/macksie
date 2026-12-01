package com.macksie.app.houses

import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The Houses' wire shapes (MEETINGS-AND-WORK.md §4.5, slice
 * W3), parsed null-tolerantly in the house style: a missing
 * field is an empty one, never a crash.
 *
 * A house is a named thing a member holds — not an account
 * class. One owner, the hands the owner names, and customers,
 * who need no role to buy. The house's furniture is five
 * rooms that already stand: its Work Board section, its shop,
 * its meeting room, its Papers drawer, and its Ledger face.
 * This package is the name over the door: the house itself,
 * and the small house face (id + name) the other rooms carry
 * on their own views.
 */

/** One named house: its owner, and the hands the owner has
 *  named. Customers stand nowhere in this record. */
data class House(
    val id: String,
    val name: String,
    val owner: String,
    val hands: List<String>,
    val createdAt: Long,
)

/** The small house face other rooms carry: a post, a record,
 *  or a paper that stands under a house's name carries the
 *  house's id and the name over its door, nothing more. On
 *  the wire it rides as an object {id, name}; a bare id
 *  string is read too, with the name unknown. */
data class HouseRef(
    val id: String,
    val name: String?,
)

/** Plain words for the Houses: who stands in a house, said
 *  plainly, and the family sentence verbatim. Pure, so the
 *  suites can hold every sentence to the design. */
object HousesWords {

    /** The Core's family sentence, verbatim. Houses are
     *  absent for family accounts; where /me does not name
     *  the standing, this sentence is the backstop and the
     *  screens show it whole. */
    const val FAMILY_SENTENCE =
        "A family member cannot use Houses. The family version has no Houses."

    /** Am I this house's owner? */
    fun isOwner(house: House, me: String): Boolean = house.owner == me

    /** Am I one of this house's hands? */
    fun isHand(house: House, me: String): Boolean = house.hands.contains(me)

    /** My standing in this house, in plain words. */
    fun standingWords(house: House, me: String): String = when {
        house.owner == me -> "You hold this house."
        house.hands.contains(me) -> "You are a hand of this house."
        else -> "You do not stand in this house."
    }

    /** The house's people, in plain words: its owner, then
     *  its hands, or the plain word that it has none yet. */
    fun peopleWords(house: House): String {
        val parts = mutableListOf("Held by ${house.owner}.")
        parts += if (house.hands.isEmpty()) {
            "No hands are named yet."
        } else {
            "Hands: ${house.hands.joinToString(", ")}."
        }
        return parts.joinToString(" ")
    }

    /** A day, in plain words: 29 November 2026. */
    fun dateWords(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return runCatching {
            DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochSecond(epochSeconds))
        }.getOrDefault("")
    }
}

object HousesWire {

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

    /** A moment as the Core speaks it: unix seconds, or
     *  millis when the number is plainly that big. */
    private fun at(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (json.isNull(name)) continue
            val raw = json.opt(name) ?: continue
            when (raw) {
                is Number -> {
                    val value = raw.toLong()
                    return if (value > 10_000_000_000L) value / 1000 else value
                }
                is String -> raw.toLongOrNull()?.let { return it }
            }
        }
        return 0L
    }

    private fun names(json: JSONObject, key: String): List<String> {
        val out = mutableListOf<String>()
        val array = json.optJSONArray(key) ?: return out
        for (i in 0 until array.length()) {
            array.optString(i).takeIf { it.isNotBlank() }?.let { out += it }
        }
        return out
    }

    fun parseHouse(json: JSONObject): House = House(
        id = str(json, "id"),
        name = str(json, "name"),
        owner = str(json, "owner"),
        hands = names(json, "hands"),
        createdAt = at(json, "created_at", "createdAt"),
    )

    /** A house, alone or under `house` (the create, detail,
     *  and hands answers speak the house itself). */
    fun parseHouseAnswer(root: JSONObject): House =
        parseHouse(root.optJSONObject("house") ?: root)

    private fun housesIn(array: JSONArray?): List<House> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseHouse(it) }
        }
    }

    /** A JSON answer that may be a bare array or an object. */
    fun splitRoot(text: String): Pair<JSONObject?, JSONArray?> {
        val trimmed = text.trim()
        return when {
            trimmed.startsWith("[") -> null to JSONArray(trimmed)
            trimmed.startsWith("{") -> JSONObject(trimmed) to null
            else -> JSONObject() to null
        }
    }

    /** My houses: the ones I hold and the ones I am a hand
     *  in, under `houses` (or a bare array), oldest first as
     *  the Core sends them. */
    fun parseHouseList(root: JSONObject?, bare: JSONArray?): List<House> =
        housesIn(bare ?: root?.optJSONArray("houses"))

    /** The small house face on another room's view: an object
     *  {id, name}, a bare id string, or nothing at all. The
     *  name may stand null when the Core could not resolve
     *  the house — the id still names it. */
    fun parseHouseRef(json: JSONObject, key: String = "house"): HouseRef? {
        if (json.isNull(key)) return null
        val raw = json.opt(key) ?: return null
        return when (raw) {
            is JSONObject -> HouseRef(
                id = str(raw, "id"),
                name = optStr(raw, "name"),
            ).takeIf { it.id.isNotBlank() }
            is String -> raw.takeIf { it.isNotBlank() }?.let { HouseRef(it, null) }
            else -> null
        }
    }

    /** The create body: the house's name, in plain words. */
    fun buildCreateBody(name: String): JSONObject =
        JSONObject().put("name", name)

    /** The hands body: the member's name as typed, and the
     *  act — add | remove, the Core's own words. */
    fun buildHandBody(member: String, action: String): JSONObject =
        JSONObject().put("member", member).put("action", action)
}
