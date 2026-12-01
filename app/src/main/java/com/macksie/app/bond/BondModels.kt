package com.macksie.app.bond

import org.json.JSONObject

/**
 * The bond standing, exactly as GET /api/v1/bond answers it
 * (core/src/accounts.rs BondStanding, verified against the
 * deployed Core): a flat object — bond:{with,state}|null,
 * ask_in / ask_out:{with,at,expires_at}|null, the standing
 * proposal, the pair's proposal history (the two of them only),
 * ask cooldowns, and the proposal cooldown's end (unix seconds).
 * Refusals on the writing roads come back as {error:"…"} in
 * plain words and are shown whole.
 */
data class BondBrief(val with: String, val state: String) {
    val betrothed: Boolean get() = state == "betrothed"
    fun badgeWords(): String =
        if (betrothed) "BETROTHED ❂ $with" else "COURTING $with"
}

data class BondAsk(val with: String, val at: Long, val expiresAt: Long)

data class ProposalRecord(
    val id: String,
    val from: String,
    val stone: String,
    val letter: String?,
    val at: Long,
    /** standing | yes | no | withdrawn */
    val state: String,
    val answeredAt: Long?,
) {
    /** The ceremony card's closing words, once the ring is answered. */
    fun answeredWords(): String? = when (state) {
        "yes" -> "THE RING WAS TAKEN"
        "no" -> "THE RING WAS NOT TAKEN"
        "withdrawn" -> "THE RING WAS WITHDRAWN"
        else -> null
    }
}

data class AskCooldown(val with: String, val until: Long)

data class BondStanding(
    val bond: BondBrief?,
    val askOut: BondAsk?,
    val askIn: BondAsk?,
    val standingProposal: ProposalRecord?,
    val proposals: List<ProposalRecord>,
    val askCooldowns: List<AskCooldown>,
    val proposalCooldownUntil: Long?,
) {
    fun proposalById(id: String): ProposalRecord? =
        proposals.firstOrNull { it.id == id } ?: standingProposal?.takeIf { it.id == id }

    /** Can this member propose right now (ignoring the cooldown,
     *  which the words below name)? */
    val canPropose: Boolean get() = bond != null && !bond.betrothed && standingProposal == null

    fun cooldownWords(nowUnix: Long): String? {
        val until = proposalCooldownUntil ?: return null
        if (until <= nowUnix) return null
        val days = (until - nowUnix + 86_399) / 86_400
        return "A new proposal waits — $days day${if (days == 1L) "" else "s"} yet."
    }
}

object BondWire {
    fun parseStanding(json: JSONObject): BondStanding = BondStanding(
        bond = json.optJSONObject("bond")?.let {
            BondBrief(it.optString("with"), it.optString("state"))
        },
        askOut = parseAsk(json.optJSONObject("ask_out")),
        askIn = parseAsk(json.optJSONObject("ask_in")),
        standingProposal = json.optJSONObject("standing_proposal")?.let { parseProposal(it) },
        proposals = buildList {
            val arr = json.optJSONArray("proposals") ?: return@buildList
            for (i in 0 until arr.length()) add(parseProposal(arr.getJSONObject(i)))
        },
        askCooldowns = buildList {
            val arr = json.optJSONArray("ask_cooldowns") ?: return@buildList
            for (i in 0 until arr.length()) {
                val c = arr.getJSONObject(i)
                add(AskCooldown(c.optString("with"), c.optLong("until")))
            }
        },
        proposalCooldownUntil = if (json.has("proposal_cooldown_until") && !json.isNull("proposal_cooldown_until")) {
            json.optLong("proposal_cooldown_until")
        } else {
            null
        },
    )

    private fun parseAsk(json: JSONObject?): BondAsk? = json?.let {
        BondAsk(it.optString("with"), it.optLong("at"), it.optLong("expires_at"))
    }

    fun parseProposal(json: JSONObject): ProposalRecord = ProposalRecord(
        id = json.optString("id"),
        from = json.optString("from"),
        stone = json.optString("stone"),
        letter = if (json.has("letter") && !json.isNull("letter")) json.optString("letter").ifBlank { null } else null,
        at = json.optLong("at"),
        state = json.optString("state"),
        answeredAt = if (json.has("answered_at") && !json.isNull("answered_at")) json.optLong("answered_at") else null,
    )
}
