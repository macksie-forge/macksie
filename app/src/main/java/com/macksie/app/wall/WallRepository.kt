package com.macksie.app.wall

import kotlinx.coroutines.flow.StateFlow

/**
 * The Wall's roads on the home Core (Kit Wall W1): the
 * shelf, the take, the remove, and the Kart board. Every
 * road rides the member session and acts only as that
 * member. A refusal arrives in the Core's own plain words
 * and is carried back whole.
 *
 * The repository holds the installed set as a standing
 * [StateFlow]: its standing initial value is the full
 * kingdom set — the Core's default is all-installed, so
 * the two agree before any road answers — refreshed from
 * GET /api/v1/wall, and updated from each act's answer. A
 * stopped road leaves the standing set unchanged; nothing
 * here ever invents one.
 */
interface WallRepository {

    /** The installed kit ids, standing. */
    val installedKits: StateFlow<Set<String>>

    /** Read the shelf whole and refresh the standing set
     *  from its answer. */
    suspend fun shelf(): WallShelf

    /** Refresh the standing set from the shelf's answer;
     *  a stopped road leaves it unchanged. */
    suspend fun refreshInstalled()

    /** Take a kit onto the butterfly; the standing set
     *  updates from the road's answer, which is returned. */
    suspend fun install(kit: String): Set<String>

    /** Take a kit off the butterfly; the standing set
     *  updates from the road's answer, which is returned. */
    suspend fun remove(kit: String): Set<String>

    /** The Kart board, or its unlit sentence. */
    suspend fun kartBoard(): KartAnswer

    companion object {
        /** The standing set before any road answers: the
         *  full kingdom set, the Core's own default. */
        val DEFAULT_INSTALLED: Set<String> =
            setOf("road", "channels", "sentry", "kart")
    }
}
