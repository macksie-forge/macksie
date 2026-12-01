package com.macksie.app.split

/**
 * The Split road on the home Core (PROFIT-SHARING.md): one
 * member's counted view of the gift pot, divided on paper by
 * the public rule. This road rides the member session and
 * reads only as that member — it is NOT a porch road: the
 * entrance's anonymous client never attaches a session, and
 * the Core resolves /api/v1/split against the member's
 * Bearer token, so the Split lives here beside the other
 * member roads (the Benevolence pattern), never in the
 * porch's EntranceRepository.
 *
 * The machinery computes and shows; it does not pay.
 * Settlement stands counsel_pending, and the boundary words
 * arrive in the answer itself, carried whole.
 */
interface SplitRepository {
    /** The Split's counted view: the pot divided on paper by
     *  the public rule, and the reader's own counted share. */
    suspend fun split(): SplitView
}
