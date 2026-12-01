package com.macksie.app.arrangement

import kotlinx.coroutines.delay

/**
 * The fake arrangement road, for the suites and the bench:
 * the Core's own shapes, spoken back. The standing fixture
 * is one member's small arrangement — a kit hung in the
 * Commons, the Fair gone quiet, Talk pinned — over the
 * house set everywhere else.
 */
class FakeArrangementRepository(
    private val standing: Arrangement = FIXTURE,
) : ArrangementRepository {

    override suspend fun arrangement(): Arrangement {
        delay(30)
        return standing
    }

    companion object {
        /** The house set: an empty file draws as today. */
        val HOUSE_SET = Arrangement.HOUSE

        /** One member's arrangement, in the road's own shape:
         *  the Road's kit hung in space 14, space 21 quiet,
         *  space 1 pinned. */
        val FIXTURE = Arrangement(
            version = 1,
            spaces = mapOf(
                14 to ArrangementEntry(kit = "road"),
                21 to ArrangementEntry(quiet = true),
                1 to ArrangementEntry(pinned = true),
            ),
        )
    }
}
