package com.macksie.app.split

/**
 * The sandbox Split: the counted view walked locally, in the
 * Core's real shapes — and honestly empty: no gift days have
 * been divided, every total stands at zero, settlement stands
 * counsel_pending, and the boundary words stand as the Core
 * prints them. Nothing here is a payment or a spendable
 * balance, and no figure is invented.
 */
class FakeSplitRepository : SplitRepository {

    override suspend fun split(): SplitView = SplitView(
        bankConfigured = false,
        settlement = SplitSettlement(
            status = "counsel_pending",
            words = "The Split's books are kept in the open and every share is counted. " +
                "No money moves yet: the legal shape of the Split is counsel's to set, " +
                "and settlement waits for it. Nothing here is a payment, a promise of " +
                "payment, or a balance you can spend.",
        ),
        rule = SplitRule(
            eras = listOf(
                SplitEra(name = "two", founderPct = 10.0, commonsPct = 20.0, membersPct = 70.0, belowUsd = 33333.0),
                SplitEra(name = "town", founderPct = 5.0, commonsPct = 20.0, membersPct = 75.0, belowUsd = 1000000.0),
                SplitEra(name = "world", founderPct = 3.0, commonsPct = 20.0, membersPct = 77.0, belowUsd = null),
            ),
            eraNow = "two",
            citizenship = "One third of the Members' Door is shared equally among the day's members; two thirds divide by Standing.",
            commonsCapMonths = 33,
            commonsMonthlyCostsUsd = 5.35,
            feeReserveDeclared = false,
        ),
        totals = SplitTotals(
            daysDivided = 0,
            inflowSats = 0,
            feeReserveSats = 0,
            founderSats = 0,
            commonsSats = 0,
            commonsOverflowSats = 0,
            membersSats = 0,
            residualSats = 0,
        ),
        commons = SplitCommons(
            reserveSats = 0,
            reserveUsd = null,
            targetUsd = 176.55,
            full = false,
        ),
        mine = SplitMine(
            member = "",
            citizenshipSats = 0,
            standingSats = 0,
            totalSats = 0,
            totalUsd = null,
            status = "waiting",
            days = 0,
        ),
    )
}
