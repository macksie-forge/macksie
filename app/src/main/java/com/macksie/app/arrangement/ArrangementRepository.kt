package com.macksie.app.arrangement

/**
 * The arrangement road on the home Core: read-only in this
 * lane (the desktop door is the editor). The read rides the
 * member session and acts only as that member. A stopped
 * road leaves the caller with the house set — the faces
 * never invent an arrangement.
 */
interface ArrangementRepository {

    /** The member's arrangement, or the house set when the
     *  file stands empty. Since Wave 3 this is the EFFECTIVE
     *  arrangement for this phone — its own copy laid over
     *  the shared truth when a copy stands, the shared truth
     *  itself when none does — so every face that draws the
     *  arrangement draws the effective truth through the
     *  one shaping, exactly as it drew the shared truth. */
    suspend fun arrangement(): Arrangement

    /** The device view (Wave 3): the effective truth, the
     *  shared truth beside it, and whether this phone's own
     *  copy stands. The default shapes the view from the
     *  plain read — no copy standing — which is the truth
     *  for every road that knows nothing of device copies. */
    suspend fun deviceView(): ArrangementDeviceView =
        arrangement().let { ArrangementDeviceView(effective = it, shared = it) }
}
