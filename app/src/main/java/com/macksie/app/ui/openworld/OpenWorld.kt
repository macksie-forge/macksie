package com.macksie.app.ui.openworld

import com.macksie.app.ui.butterfly.ButterflyLayout

/**
 * The open world (APP-OPEN-WORLD.md): the grid is the world, present
 * from the first frame. Being logged out is a STATE of the grid, not
 * a wall in front of it.
 *
 * Three key-states stand on this grid (§4.3 of the plan): no key,
 * the troll key (Slice 2), and the member. The member state is the
 * session's presence, unchanged; the stranger state is what
 * [OpenGridScreen] renders; the troll state is the same stranger
 * grid with the lesser key held — the Bridge lit for the mask, the
 * member doors still knocking, the centre still asleep.
 */
enum class KeyState { STRANGER, TROLL, MEMBER }

/**
 * A public reading room and the space it lives on. Rooms are fed by
 * the entrance's public APIs (see com.macksie.app.porch) and need
 * no key at all. BOARDS and BANK are the stranger's faces of shared
 * spaces: a member's 4 is their seed boards and their 19 is the
 * Ledger — the faces change with the key held, per the plan.
 */
enum class PublicRoom(
    val space: Int,
    val sigil: String,
    val roomName: String,
    val note: String,
) {
    LIBRARY(
        9, "¶", "THE LIBRARY",
        "The knight's shelf of free works. Nothing is hosted here — each work opens at its own source.",
    ),
    CHARTER(
        12, "☥", "THE CHARTER",
        "The one written stone. It keeps its words.",
    ),
    PLAZA(
        14, "⬡", "THE PLAZA",
        "What the Table has placed in the open.",
    ),
    COMMONS(
        15, "◉", "THE COMMONS",
        "The common ground — what the Table has placed here.",
    ),
    BRIDGE(
        16, "∩", "THE BRIDGE",
        "The troll board: every visible post from the road, placed or not.",
    ),
    BOARDS(
        4, "▦", "THE BOARDS",
        "Boards the trolls are growing. A board flies open when its streak stands full.",
    ),
    BANK(
        19, "●", "THE BANK",
        "The treasury stone, watched in the open by anyone.",
    ),
    FORGE(
        17, "⚒", "THE FORGE",
        "The code workshop: projects kept in Macksie's own git hosting — branches, the history of changes, and files, read in the open. Looking only; nothing here can be changed.",
    ),
    HERALD(
        8, "◎", "THE HERALD",
        "The kingdom's newspaper corner: news from named sources, a soapbox where anyone may stand and write — and the Podcast Room, voices on a shelf you keep yourself.",
    ),
    IVY(
        11, "❧", "THE IVY",
        "The climbing showcase: moving pictures the Table has placed, and — within — the Channels: your own television, from codes you bring yourself.",
    ),
    HARP(
        20, "♫", "THE HARP",
        "The music house: sounding stones the Table has placed, played where they stand.",
    ),
    ;

    companion object {
        fun at(space: Int): PublicRoom? = entries.firstOrNull { it.space == space }
    }
}

/** The stranger's map of the grid: which spaces are lit for anyone,
 *  which knock, and which simply stand empty for now. */
object OpenFaces {

    /** Spaces whose sheets are public rooms (lit for everyone). */
    val publicSpaces: Set<Int> = PublicRoom.entries.map { it.space }.toSet()

    /** Member rooms: present, visible, and knocking — never hidden.
     *  Opening one shows the door and the other way in (the bridge). */
    val memberDoorSpaces: Set<Int> = setOf(1, 2, 3, 5, 6, 7, 13, 18, 23, 24, 25, 26, 29, 30, 31, 32)

    /** Spaces rendered dim on the stranger's grid: the knocking
     *  member doors plus every space where nothing stands yet for
     *  anyone. Dù (22) and the centre (33) are never in this set —
     *  she is awake for strangers, and the centre is drawn asleep by
     *  its own dimming. */
    val dimSpaces: Set<Int> =
        (1..32).toSet() - publicSpaces - setOf(22)

    /** The spaces that are neither public nor member doors nor
     *  Dù's: honest empties, for strangers as for members. */
    fun isHonestEmpty(space: Int): Boolean =
        space != ButterflyLayout.CENTRE && space != 22 &&
            space !in publicSpaces && space !in memberDoorSpaces
}
