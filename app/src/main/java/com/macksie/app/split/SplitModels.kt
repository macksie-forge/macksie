package com.macksie.app.split

import org.json.JSONObject

/**
 * The Split's counted view for one member (PROFIT-SHARING.md),
 * in the Core's real wire shape (core/src/split.rs member_view):
 * the gift pot that flowed in, divided on paper by the public
 * rule — three doors by era, the Commons reserve against its
 * target, and the reader's own counted share. Settlement stands
 * counsel_pending: [SplitSettlement.words] is the boundary
 * sentence the Core itself prints, carried whole so every face
 * speaks it verbatim. Nothing in this view is a payment, and
 * no field here may be read as one.
 *
 * Percentages arrive as *_pct numbers already in percent
 * (10.0 = 10 of every 100). Era thresholds and Commons and
 * share values arrive in DOLLARS (below_usd, target_usd,
 * reserve_usd, total_usd), never in cents. There is no dust
 * object on the wire: the dust standing is [SplitMine.status]
 * directly.
 */
data class SplitSettlement(
    val status: String,
    val words: String,
)

/** One era of the Split: the three doors as percents, and the
 *  cumulative-inflow ceiling the era governs in dollars
 *  (null is the open sky — the world era). */
data class SplitEra(
    val name: String,
    val founderPct: Double,
    val commonsPct: Double,
    val membersPct: Double,
    val belowUsd: Double?,
)

/** The public rule the pot is divided by: every era, the era
 *  that stands now, how the Members' Door itself divides, and
 *  the Commons cap's own figures. */
data class SplitRule(
    val eras: List<SplitEra>,
    val eraNow: String,
    val citizenship: String,
    val commonsCapMonths: Int,
    val commonsMonthlyCostsUsd: Double,
    val feeReserveDeclared: Boolean,
) {
    /** The era that stands now, by the Core's own naming. */
    fun currentEra(): SplitEra? = eras.firstOrNull { it.name == eraNow } ?: eras.firstOrNull()
}

/** The whole pot's counted totals, as the Core folds them.
 *  [daysDivided] lives inside totals on the wire. */
data class SplitTotals(
    val daysDivided: Int,
    val inflowSats: Long,
    val feeReserveSats: Long,
    val founderSats: Long,
    val commonsSats: Long,
    val commonsOverflowSats: Long,
    val membersSats: Long,
    val residualSats: Long,
)

/** The Commons reserve against its published target, in
 *  dollars. [reserveUsd] is null when no price stands. */
data class SplitCommons(
    val reserveSats: Long,
    val reserveUsd: Double?,
    val targetUsd: Double,
    val full: Boolean,
)

/** The reader's own counted share: the equal citizenship slice
 *  and the Standing slice, folded together. Counted only.
 *  [status] is the dust standing directly — waiting,
 *  ready_lightning, ready_onchain, or unvalued, exactly as
 *  the Core words it. [totalUsd] is dollars, or null when no
 *  price stands. */
data class SplitMine(
    val member: String,
    val citizenshipSats: Long,
    val standingSats: Long,
    val totalSats: Long,
    val totalUsd: Double?,
    val status: String,
    val days: Int,
)

/** The Split as one member reads it: the boundary, the rule,
 *  the totals, the Commons, and their own counted share. */
data class SplitView(
    val bankConfigured: Boolean,
    val settlement: SplitSettlement,
    val rule: SplitRule,
    val totals: SplitTotals,
    val commons: SplitCommons,
    val mine: SplitMine,
) {
    /** The era that stands now (the panel's era line). */
    val era: SplitEra? get() = rule.currentEra()

    /** Gift days counted so far — totals.days_divided. */
    val daysDivided: Int get() = totals.daysDivided
}

/** The Split wire parser, in the house style: a missing field
 *  is an empty one, never a crash; a null dollar value stays
 *  null, never a folded zero. */
object SplitWire {

    fun parse(json: JSONObject): SplitView {
        val settlement = json.optJSONObject("settlement") ?: JSONObject()
        val rule = json.optJSONObject("rule") ?: JSONObject()
        val totals = json.optJSONObject("totals") ?: JSONObject()
        val commons = json.optJSONObject("commons") ?: JSONObject()
        val mine = json.optJSONObject("mine") ?: JSONObject()
        val erasJson = rule.optJSONArray("eras")
        val eras = if (erasJson == null) {
            emptyList()
        } else {
            (0 until erasJson.length()).map { index ->
                val era = erasJson.optJSONObject(index) ?: JSONObject()
                SplitEra(
                    name = era.optString("name"),
                    founderPct = era.optDouble("founder_pct"),
                    commonsPct = era.optDouble("commons_pct"),
                    membersPct = era.optDouble("members_pct"),
                    belowUsd = era.nullDouble("below_usd"),
                )
            }
        }
        return SplitView(
            bankConfigured = json.optBoolean("bank_configured"),
            settlement = SplitSettlement(
                status = settlement.optString("status"),
                words = settlement.optString("words"),
            ),
            rule = SplitRule(
                eras = eras,
                eraNow = rule.optString("era_now"),
                citizenship = rule.optString("citizenship"),
                commonsCapMonths = rule.optInt("commons_cap_months"),
                commonsMonthlyCostsUsd = rule.optDouble("commons_monthly_costs_usd"),
                feeReserveDeclared = rule.optBoolean("fee_reserve_declared"),
            ),
            totals = SplitTotals(
                daysDivided = totals.optInt("days_divided"),
                inflowSats = totals.optLong("inflow_sats"),
                feeReserveSats = totals.optLong("fee_reserve_sats"),
                founderSats = totals.optLong("founder_sats"),
                commonsSats = totals.optLong("commons_sats"),
                commonsOverflowSats = totals.optLong("commons_overflow_sats"),
                membersSats = totals.optLong("members_sats"),
                residualSats = totals.optLong("residual_sats"),
            ),
            commons = SplitCommons(
                reserveSats = commons.optLong("reserve_sats"),
                reserveUsd = commons.nullDouble("reserve_usd"),
                targetUsd = commons.optDouble("target_usd"),
                full = commons.optBoolean("full"),
            ),
            mine = SplitMine(
                member = mine.optString("member"),
                citizenshipSats = mine.optLong("citizenship_sats"),
                standingSats = mine.optLong("standing_sats"),
                totalSats = mine.optLong("total_sats"),
                totalUsd = mine.nullDouble("total_usd"),
                status = mine.optString("status"),
                days = mine.optInt("days"),
            ),
        )
    }

    /** A double that may stand null on the wire: null stays
     *  null, never a folded zero. */
    private fun JSONObject.nullDouble(key: String): Double? =
        if (has(key) && !isNull(key)) optDouble(key) else null
}
