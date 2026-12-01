package com.macksie.app.meet

import org.json.JSONObject
import java.util.Base64

/**
 * Meet's shapes, as the entrance's meet.js serves them (that file
 * is the authority; read 2026-11-29):
 *
 *  state:  {ok, entered, kind, profile:{symbols, photoId, hidden,
 *          mode, bond:{with,state}|null}|null, signs:[…]}
 *  cards:  {ok, cards:[{profileId, name, member, symbols,
 *          photoUrl, photoBlurred, mode, bond}], mode}
 *  thread view: {id, sealed, createdAt,
 *          partner:{name, member, symbols, photoUrl, photoBlurred,
 *                   revealedName|null},
 *          counts:{mine, theirs, unblurAt}, photoClear,
 *          video:{mine, theirs, open}, videoCalls, videoNote,
 *          names:{mine, theirs, open}}
 *  thread messages: {id, mine, kind:text|voice, text, media, mime, at}
 *
 * A member's name shows as ᚦ until its owner reveals it (rung 4).
 */

data class MeetBondBadge(val with: String, val state: String) {
    fun words(): String = if (state == "betrothed") "BETROTHED ❂ $with" else "COURTING $with"
}

data class MeetProfile(
    val symbols: List<String>,
    val photoId: String?,
    val hidden: Boolean,
    val mode: String,
    val bond: MeetBondBadge?,
)

data class MeetState(
    val entered: Boolean,
    val kind: String,
    val profile: MeetProfile?,
    val signs: List<String>,
)

data class MeetCard(
    val profileId: String,
    val name: String,
    val member: Boolean,
    val symbols: List<String>,
    val photoUrl: String?,
    val mode: String,
    val bond: MeetBondBadge?,
)

data class MeetPartner(
    val name: String,
    val member: Boolean,
    val symbols: List<String>,
    val photoUrl: String?,
    val photoBlurred: Boolean,
    val revealedName: String?,
)

data class MeetThreadView(
    val id: String,
    val sealed: Boolean,
    val partner: MeetPartner,
    val countsMine: Int,
    val countsTheirs: Int,
    val unblurAt: Int,
    val photoClear: Boolean,
    val videoMine: Boolean,
    val videoTheirs: Boolean,
    val videoOpen: Boolean,
    val videoCalls: Int,
    val videoNote: String?,
    val namesMine: Boolean,
    val namesTheirs: Boolean,
    val namesOpen: Boolean,
)

data class MeetMessage(
    val id: String,
    val mine: Boolean,
    val kind: String,
    val text: String?,
    val media: String?,
    val mime: String?,
    val at: String,
)

data class MeetThreadFull(val view: MeetThreadView, val messages: List<MeetMessage>)

/**
 * The ladder, read from a thread view (pure; §4): which rungs
 * stand and which buttons the thread shows. Rung 2 is the clear
 * face (33 each way), rung 3 is video by two yeses, rung 4 is
 * names after three finished calls.
 */
data class LadderState(
    val rung2Clear: Boolean,
    val toClearMine: Int,
    val toClearTheirs: Int,
    val rung3Open: Boolean,
    val showVideoButtons: Boolean,
    val myVideoYes: Boolean,
    val rung4Open: Boolean,
    val showRevealButton: Boolean,
    val partnerName: String?,
    val showCallButton: Boolean,
)

object MeetLadder {
    const val CALLS_FOR_NAMES = 3

    fun read(view: MeetThreadView, bothMembers: Boolean): LadderState = LadderState(
        rung2Clear = view.photoClear,
        toClearMine = (view.unblurAt - view.countsMine).coerceAtLeast(0),
        toClearTheirs = (view.unblurAt - view.countsTheirs).coerceAtLeast(0),
        rung3Open = view.videoOpen,
        showVideoButtons = view.photoClear && !view.sealed,
        myVideoYes = view.videoMine,
        rung4Open = view.namesOpen || view.videoCalls >= CALLS_FOR_NAMES,
        showRevealButton = (view.namesOpen || view.videoCalls >= CALLS_FOR_NAMES) && !view.namesMine && !view.sealed,
        partnerName = view.partner.revealedName,
        showCallButton = view.videoOpen && bothMembers && !view.sealed,
    )

    /** Cards stand only on their own shelf (§4 rung 1). The
     *  entrance already shelves them; this is the client's own
     *  keeping of the same law for any list it is handed. */
    fun cardsForShelf(cards: List<MeetCard>, mode: String): List<MeetCard> =
        cards.filter { it.mode == mode }
}

/**
 * The member pass (§2): `mkp1.<base64url(payload)>.<seal>`, the
 * payload {v, member, bond, iat, exp} with a 15-minute life. The
 * app never verifies the seal — that is the entrance's work — it
 * only reads the expiry so it can fetch a fresh pass before the
 * held one fades. A pass is a key to a room, cached only until
 * expiry: the one justified device-only keeping in item (c).
 */
object MeetPass {
    const val REFRESH_SKEW_SECONDS = 60L

    fun expiryUnix(pass: String): Long? {
        val parts = pass.split('.')
        if (parts.size != 3 || parts[0] != "mkp1") return null
        return try {
            val json = String(Base64.getUrlDecoder().decode(parts[1]), Charsets.UTF_8)
            JSONObject(json).optLong("exp").takeIf { it > 0 }
        } catch (e: Exception) {
            null
        }
    }

    fun memberName(pass: String): String? {
        val parts = pass.split('.')
        if (parts.size != 3 || parts[0] != "mkp1") return null
        return try {
            JSONObject(String(Base64.getUrlDecoder().decode(parts[1]), Charsets.UTF_8))
                .optString("member").ifBlank { null }
        } catch (e: Exception) {
            null
        }
    }

    /** True when there is no usable pass, or the held one is
     *  inside the refresh skew of its expiry. */
    fun needsRefresh(pass: String?, nowUnix: Long, skewSeconds: Long = REFRESH_SKEW_SECONDS): Boolean {
        if (pass.isNullOrBlank()) return true
        val exp = expiryUnix(pass) ?: return true
        return exp - nowUnix <= skewSeconds
    }
}

object MeetWire {
    fun parseBadge(json: JSONObject?): MeetBondBadge? {
        if (json == null) return null
        val with = json.optString("with").ifBlank { return null }
        return MeetBondBadge(with, json.optString("state").ifBlank { "courting" })
    }

    fun parseState(json: JSONObject): MeetState = MeetState(
        entered = json.optBoolean("entered"),
        kind = json.optString("kind"),
        profile = json.optJSONObject("profile")?.let { p ->
            MeetProfile(
                symbols = stringList(p.optJSONArray("symbols")),
                photoId = p.optString("photoId").ifBlank { null },
                hidden = p.optBoolean("hidden"),
                mode = p.optString("mode").ifBlank { "courting" },
                bond = parseBadge(p.optJSONObject("bond")),
            )
        },
        signs = stringList(json.optJSONArray("signs")),
    )

    fun parseCard(json: JSONObject): MeetCard = MeetCard(
        profileId = json.optString("profileId"),
        name = json.optString("name"),
        member = json.optBoolean("member"),
        symbols = stringList(json.optJSONArray("symbols")),
        photoUrl = json.optString("photoUrl").ifBlank { null },
        mode = json.optString("mode").ifBlank { "courting" },
        bond = parseBadge(json.optJSONObject("bond")),
    )

    fun parseThreadView(json: JSONObject): MeetThreadView {
        val partner = json.optJSONObject("partner") ?: JSONObject()
        val counts = json.optJSONObject("counts") ?: JSONObject()
        val video = json.optJSONObject("video") ?: JSONObject()
        val names = json.optJSONObject("names") ?: JSONObject()
        return MeetThreadView(
            id = json.optString("id"),
            sealed = json.optBoolean("sealed"),
            partner = MeetPartner(
                name = partner.optString("name").ifBlank { "ᚦ" },
                member = partner.optBoolean("member"),
                symbols = stringList(partner.optJSONArray("symbols")),
                photoUrl = partner.optString("photoUrl").ifBlank { null },
                photoBlurred = partner.optBoolean("photoBlurred", true),
                revealedName = if (partner.has("revealedName") && !partner.isNull("revealedName")) {
                    partner.optString("revealedName").ifBlank { null }
                } else {
                    null
                },
            ),
            countsMine = counts.optInt("mine"),
            countsTheirs = counts.optInt("theirs"),
            unblurAt = counts.optInt("unblurAt", 33),
            photoClear = json.optBoolean("photoClear"),
            videoMine = video.optBoolean("mine"),
            videoTheirs = video.optBoolean("theirs"),
            videoOpen = video.optBoolean("open"),
            videoCalls = json.optInt("videoCalls"),
            videoNote = if (json.has("videoNote") && !json.isNull("videoNote")) json.optString("videoNote").ifBlank { null } else null,
            namesMine = names.optBoolean("mine"),
            namesTheirs = names.optBoolean("theirs"),
            namesOpen = names.optBoolean("open"),
        )
    }

    fun parseMessage(json: JSONObject): MeetMessage = MeetMessage(
        id = json.optString("id"),
        mine = json.optBoolean("mine"),
        kind = json.optString("kind").ifBlank { "text" },
        text = if (json.has("text") && !json.isNull("text")) json.optString("text") else null,
        media = json.optString("media").ifBlank { null },
        mime = json.optString("mime").ifBlank { null },
        at = json.optString("at"),
    )

    private fun stringList(arr: org.json.JSONArray?): List<String> {
        if (arr == null) return emptyList()
        return (0 until arr.length()).map { arr.optString(it) }.filter { it.isNotBlank() }
    }
}
