package com.macksie.app.papers

import com.macksie.app.houses.HouseRef
import com.macksie.app.houses.HousesWire
import org.json.JSONArray
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The Papers' wire shapes (MEETINGS-AND-WORK.md §4.2, slice
 * W2), parsed null-tolerantly in the house style: a missing
 * field is an empty one, never a crash.
 *
 * Two drawers. A PRIVATE paper is the member's own document:
 * read by its owner, and by a named member under a live grant
 * the owner made for a named time. An AGREEMENT is words
 * between two members, fixed when the agreement is made, and
 * signed by both with their device keys: the device signs the
 * 32 raw bytes of the paper's text hash (the SHA-256 of the
 * exact words), ECDSA P-256 over SHA-256, DER-encoded, base64.
 *
 * What a sign proves is key, words, and time. What the words
 * are worth in law is not the app's to say — the honesty line
 * stands on the agreement's face in plain words.
 */

/** One named grant on a private paper: this member may read
 *  the paper until [expiresAt]. The grant list stands only in
 *  the owner's view of a paper. */
data class PaperGrant(
    val member: String,
    val grantedAt: Long,
    val expiresAt: Long,
)

/** One party's sign on an agreement: who signed, the device
 *  key they signed with, the sign itself, and when. */
data class PaperSignature(
    val signer: String,
    val pubkey: String,
    val signature: String,
    val signedAt: Long,
)

/** One paper. [kind] in the Core's words: private | agreement.
 *  [other] names an agreement's second party and is null on a
 *  private paper. [grants] is the owner's grant list, and is
 *  null in every other view. [granted] marks a paper that
 *  stands in my list because its owner granted it to me, and
 *  [grantExpiresAt] says when that grant ends. [textHash] is
 *  the SHA-256 of the exact words, spelled in hex. */
data class Paper(
    val id: String,
    val owner: String,
    val kind: String,
    val title: String,
    val text: String,
    val other: String?,
    val grants: List<PaperGrant>?,
    val granted: Boolean,
    val grantExpiresAt: Long?,
    val signatures: List<PaperSignature>,
    val signed: Boolean,
    val createdAt: Long,
    val textHash: String,
    /** The house this paper rests under (W3, §4.5): its id
     *  and the name over its door, or null when the paper
     *  rests under its owner's own name. */
    val house: HouseRef? = null,
)

/** One stored sign, re-checked by the verify road: who signed,
 *  when, and whether the sign reads true over the paper's
 *  words under the key it was made with. */
data class SignatureCheck(
    val signer: String,
    val signedAt: Long,
    val verifies: Boolean,
)

/** The verify road's answer: the paper's hash, whether the
 *  words shown still hash to it, and each sign's standing. */
data class VerifyAnswer(
    val textHash: String,
    val hashMatches: Boolean,
    val signatures: List<SignatureCheck>,
)

/** Plain words for the Papers: the drawers, the grants, the
 *  signing state, and the verify answer, each said in one
 *  plain sentence. Pure, so the suites can hold every sentence
 *  to the design. */
object PapersWords {

    /** The Core's family sentence, verbatim. The Papers are
     *  absent for family accounts; where /me does not name the
     *  standing, this sentence is the backstop and the screens
     *  show it whole. */
    const val FAMILY_SENTENCE =
        "A family member cannot use the Papers. The family version has no Papers."

    /** The honesty line (§4.2), standing on every agreement's
     *  face: the signs prove who signed these exact words, and
     *  when. What the words are worth in law is not the app's
     *  to say. */
    const val HONESTY =
        "These signs prove who signed these exact words, and when. " +
            "What the words are worth in law is for a court to say, not this app."

    /** The agreement's fixed words, said plainly. */
    const val FIXED_WORDS =
        "These words cannot change. Both of you sign the same words."

    /** A paper's kind in plain words. */
    fun kindWords(kind: String): String = when (kind) {
        "private" -> "A private paper"
        "agreement" -> "An agreement"
        else -> kind
    }

    /** The grant, said before it is made: who will read the
     *  paper, and for how long. */
    fun grantSentence(member: String, days: Long): String =
        if (days == 1L) {
            "$member can read this paper for 1 day."
        } else {
            "$member can read this paper for $days days."
        }

    /** A standing grant on my paper, in the owner's view. */
    fun grantStandingWords(grant: PaperGrant): String {
        val until = dateWords(grant.expiresAt)
        return if (until.isNotBlank()) {
            "${grant.member} can read this paper until $until."
        } else {
            "${grant.member} can read this paper."
        }
    }

    /** A paper granted to me, in my view: whose it is, and when
     *  my reading of it ends. */
    fun grantedToMeWords(paper: Paper): String {
        val until = paper.grantExpiresAt?.let { dateWords(it) }.orEmpty()
        return if (until.isNotBlank()) {
            "Shared with you by ${paper.owner}. You can read it until $until."
        } else {
            "Shared with you by ${paper.owner}."
        }
    }

    /** Has this member signed this agreement? */
    fun hasSigned(paper: Paper, member: String): Boolean =
        paper.signatures.any { it.signer == member }

    /** An agreement's two parties: its maker and its other. */
    fun parties(paper: Paper): List<String> =
        listOfNotNull(paper.owner, paper.other)

    /** The other party from where I stand: the one who is not
     *  me. Null when I am not one of the two. */
    fun otherParty(paper: Paper, me: String): String? = when {
        paper.owner == me -> paper.other
        paper.other == me -> paper.owner
        else -> null
    }

    /** Am I one of this agreement's two parties? */
    fun isParty(paper: Paper, me: String): Boolean =
        paper.owner == me || paper.other == me

    /** An agreement's signing state, in plain words: waiting
     *  for both signs, waiting for one named person, or signed
     *  by both. */
    fun signingWords(paper: Paper): String {
        val signedNames = paper.signatures.map { it.signer }
        val waiting = parties(paper).filter { it !in signedNames }
        return when {
            waiting.isEmpty() -> "Signed by both."
            signedNames.isEmpty() -> "Waiting for both signs. No one has signed yet."
            waiting.size == 1 -> {
                val signer = signedNames.first()
                "Signed by $signer. Waiting for ${waiting.first()} to sign."
            }
            else -> "Waiting for both signs."
        }
    }

    /** One party's standing on an agreement, for the face that
     *  lists both: signed, with the day, or not yet. */
    fun partyStandingWords(paper: Paper, member: String): String {
        val signature = paper.signatures.firstOrNull { it.signer == member }
        return if (signature == null) {
            "$member has not signed yet."
        } else {
            val day = dateWords(signature.signedAt)
            if (day.isNotBlank()) "$member signed on $day." else "$member has signed."
        }
    }

    /** The verify answer, in plain words: whether the words
     *  match the hash, and whether each sign reads true. When
     *  the words match and every sign is true and both parties
     *  stand signed, the answer is the one whole sentence. */
    fun verifyWords(answer: VerifyAnswer): List<String> {
        val lines = mutableListOf<String>()
        if (answer.signatures.size >= 2 &&
            answer.hashMatches &&
            answer.signatures.all { it.verifies }
        ) {
            lines += "The words match the hash. Both signs are true."
            return lines
        }
        lines += if (answer.hashMatches) {
            "The words match the hash."
        } else {
            "The words do not match the hash. These are not the words that were signed."
        }
        if (answer.signatures.isEmpty()) {
            lines += "No signs stand on this agreement yet."
        }
        for (check in answer.signatures) {
            lines += if (check.verifies) {
                "The sign of ${check.signer} is true."
            } else {
                "The sign of ${check.signer} does not read true."
            }
        }
        return lines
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

/** The signing bytes (§4.2, the Core's contract): a paper's
 *  text hash is the SHA-256 of its exact words, spelled in
 *  hex; the device signs the 32 raw bytes that hex names —
 *  never the hex spelling itself. */
object PapersSigning {

    /** The 32 raw bytes a text hash names, or null when the
     *  spelling is not a hash. */
    fun hashBytes(textHash: String): ByteArray? {
        val hex = textHash.trim()
        if (hex.length != 64) return null
        val bytes = ByteArray(32)
        for (index in 0 until 32) {
            val high = hex[index * 2].digitToIntOrNull(16) ?: return null
            val low = hex[index * 2 + 1].digitToIntOrNull(16) ?: return null
            bytes[index] = (high * 16 + low).toByte()
        }
        return bytes
    }
}

object PapersWire {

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

    private fun optAt(json: JSONObject, vararg names: String): Long? =
        at(json, *names).takeIf { it > 0L }

    fun parseGrant(json: JSONObject): PaperGrant = PaperGrant(
        member = str(json, "member"),
        grantedAt = at(json, "granted_at", "grantedAt"),
        expiresAt = at(json, "expires_at", "expiresAt"),
    )

    fun parseSignature(json: JSONObject): PaperSignature = PaperSignature(
        signer = str(json, "signer"),
        pubkey = str(json, "pubkey"),
        signature = str(json, "signature"),
        signedAt = at(json, "signed_at", "signedAt"),
    )

    fun parsePaper(json: JSONObject): Paper = Paper(
        id = str(json, "id"),
        owner = str(json, "owner"),
        kind = str(json, "kind").ifBlank { "private" },
        title = str(json, "title"),
        text = str(json, "text"),
        other = optStr(json, "other"),
        grants = if (json.isNull("grants")) {
            null
        } else {
            json.optJSONArray("grants")?.let { array ->
                (0 until array.length()).mapNotNull { index ->
                    array.optJSONObject(index)?.let { parseGrant(it) }
                }
            }
        },
        granted = !json.isNull("granted") && json.optBoolean("granted"),
        grantExpiresAt = optAt(json, "grant_expires_at", "grantExpiresAt"),
        signatures = json.optJSONArray("signatures")?.let { array ->
            (0 until array.length()).mapNotNull { index ->
                array.optJSONObject(index)?.let { parseSignature(it) }
            }
        } ?: emptyList(),
        signed = !json.isNull("signed") && json.optBoolean("signed"),
        createdAt = at(json, "created_at", "createdAt"),
        textHash = str(json, "text_hash", "textHash"),
        house = HousesWire.parseHouseRef(json),
    )

    private fun papersIn(array: JSONArray?): List<Paper> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parsePaper(it) }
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

    /** The list answer: my papers under `papers` (or a bare
     *  array) — the ones I own, the ones granted to me, and
     *  the agreements I am party to, as the Core sends them. */
    fun parsePaperList(root: JSONObject?, bare: JSONArray?): List<Paper> =
        papersIn(bare ?: root?.optJSONArray("papers"))

    /** One paper, alone or under `paper` (the create, detail,
     *  grant, revoke, edit, agreement, and sign answers). */
    fun parsePaperAnswer(root: JSONObject): Paper =
        parsePaper(root.optJSONObject("paper") ?: root)

    /** The verify answer: {text_hash, hash_matches,
     *  signatures: [{signer, signed_at, verifies}]}. */
    fun parseVerify(root: JSONObject): VerifyAnswer = VerifyAnswer(
        textHash = str(root, "text_hash", "textHash"),
        hashMatches = !root.isNull("hash_matches") && root.optBoolean("hash_matches"),
        signatures = root.optJSONArray("signatures")?.let { array ->
            (0 until array.length()).mapNotNull { index ->
                array.optJSONObject(index)?.let { check ->
                    SignatureCheck(
                        signer = str(check, "signer"),
                        signedAt = at(check, "signed_at", "signedAt"),
                        verifies = !check.isNull("verifies") && check.optBoolean("verifies"),
                    )
                }
            }
        } ?: emptyList(),
    )

    /** The create body for a private paper: the title and the
     *  words. Both ride always — an empty text is a real,
     *  empty paper. A house (W3) rides only when the paper
     *  is to rest in that house's drawer. */
    fun buildCreateBody(title: String, text: String, houseId: String? = null): JSONObject {
        val json = JSONObject().put("title", title).put("text", text)
        if (!houseId.isNullOrBlank()) json.put("house", houseId)
        return json
    }

    /** The grant body: the member who may read, and for how
     *  many days (1 to 365, the Core's own bounds). */
    fun buildGrantBody(member: String, days: Long): JSONObject =
        JSONObject().put("member", member).put("days", days)

    /** The revoke body: the member whose grant is taken back. */
    fun buildRevokeBody(member: String): JSONObject =
        JSONObject().put("member", member)

    /** The edit body: the paper's new words, whole. The text
     *  rides even when empty — an edit is the words as they
     *  now stand. */
    fun buildEditBody(text: String): JSONObject =
        JSONObject().put("text", text)

    /** The agreement body: the other party, the title, and the
     *  exact words both parties will sign. A house (W3) rides
     *  only when the agreement is to rest in that house's
     *  drawer — its two parties alone still read it. */
    fun buildAgreementBody(
        other: String,
        title: String,
        text: String,
        houseId: String? = null,
    ): JSONObject {
        val json = JSONObject().put("other", other).put("title", title).put("text", text)
        if (!houseId.isNullOrBlank()) json.put("house", houseId)
        return json
    }

    /** The sign body: the pubkey this device registered at
     *  activation, and its sign over the paper's text hash —
     *  the 32 raw bytes of the hash, ECDSA P-256 over SHA-256,
     *  DER-encoded, base64. */
    fun buildSignBody(pubkey: String, signature: String): JSONObject =
        JSONObject().put("pubkey", pubkey).put("signature", signature)
}
