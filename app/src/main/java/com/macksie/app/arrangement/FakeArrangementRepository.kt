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
    private val deviceView: ArrangementDeviceView? = null,
) : ArrangementRepository {

    override suspend fun arrangement(): Arrangement {
        delay(30)
        return deviceView?.effective ?: standing
    }

    override suspend fun deviceView(): ArrangementDeviceView {
        delay(30)
        return deviceView
            ?: ArrangementDeviceView(effective = standing, shared = standing)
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

        /** A standing copy for this phone (Wave 3): over the
         *  FIXTURE's shared truth, the copy moves the pin
         *  from space 1 to space 3 — the effective truth the
         *  phone draws pins space 3 and leaves space 1 at
         *  the house look, while the shared truth still
         *  pins space 1. */
        val COPY_VIEW = ArrangementDeviceView(
            effective = Arrangement(
                version = 1,
                spaces = mapOf(
                    14 to ArrangementEntry(kit = "road"),
                    21 to ArrangementEntry(quiet = true),
                    3 to ArrangementEntry(pinned = true),
                ),
            ),
            shared = FIXTURE,
            deviceKey = "dev-labphone01",
            copy = Arrangement(
                version = 1,
                spaces = mapOf(
                    1 to ArrangementEntry(),
                    3 to ArrangementEntry(pinned = true),
                ),
            ),
        )
    }
}
