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
     *  file stands empty. */
    suspend fun arrangement(): Arrangement
}
