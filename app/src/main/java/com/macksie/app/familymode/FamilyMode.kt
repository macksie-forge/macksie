package com.macksie.app.familymode

/**
 * THE FAMILY VERSION (KIDS-MODE.md §2): the same butterfly, a
 * walled garden inside it. This object is the mode's whole map —
 * every space's family state, in one place, pinned by the suites.
 *
 * A space is one of three things for a kid account:
 * - ABSENT: it is not there. On the grid it shows as plain
 *   lattice — no number, no sign, no words, not tappable. It is
 *   never greyed and never locked-looking: there is no door to
 *   knock on, only wall where a room will stand one day.
 * - TRANSFORMED: the space stands, with its family face — the
 *   kid's own world only, scoped by the Core roads.
 * - PRESENT: the space stands as it stands for everyone.
 *
 * Grown-up accounts never consult this map: their grid renders
 * exactly as it always has.
 */
object FamilyMode {

    enum class State { PRESENT, TRANSFORMED, ABSENT }

    /** §2's absent rows, read whole, at their CANONICAL
     *  numbers (THIRTY-THREE.md, the 2026-12-01 re-key): 6
     *  Invite (kids hold no invites), 8 Herald, 10 Rooms (no
     *  open rooms for kids), 17 Forge (no publishing), 21
     *  Fair (no markets), 24 Watchpost, 25 Beacon, 26 Wake,
     *  27 Sentry (the kingdom holds no child's place, ever)
     *  — and, from §2's closing canon, the surfaces with no
     *  family face at all: 14 Commons and the Plaza face at
     *  12 (the open public surfaces), 16 Meetings (gatherings
     *  of many stand at Talk's family rooms for kids, never
     *  as open rooms), 23 Field (the GPS game), 29 Meet
     *  (adults only), 15 Shops (a kid holds no shop and no
     *  wallet, §6), 31 Wall (the family version keeps every
     *  kit). Every number's verdict is the one it carried
     *  before the re-key: the renumbering moved names, not
     *  verdicts. */
    val ABSENT: Set<Int> = setOf(
        6, 8, 10, 14, 15, 16, 17, 21, 23, 24, 25, 26, 27, 29, 31,
    )

    /** §2's transformed rows: 1 Talk, 2 Mail, 5 Gifts (family
     *  giving only), 11 Ivy, 13 Table, 19 Ledger (the child's
     *  Book), 20 Harp, 28 Road, 30 Drawer, 33 Centre. */
    val TRANSFORMED: Set<Int> = setOf(1, 2, 5, 11, 13, 19, 20, 28, 30, 33)

    /** The state of one space in the family version. Spaces the
     *  table does not name stand present: 3 Play, 4 Know,
     *  7 Photos, 9 Library, 12 (the Plaza's space — a kid's
     *  face of it is the Charter door, the one written stone;
     *  the Plaza's public face never stands for a kid), 18
     *  Workbench, 22 Dù, 32 Files — the kid's own shelves and
     *  the make-first heart. */
    fun state(space: Int): State = when (space) {
        in ABSENT -> State.ABSENT
        in TRANSFORMED -> State.TRANSFORMED
        else -> State.PRESENT
    }

    /** The plain lattice set for a kid's grid, over MODULE
     *  numbers (the layout may move a module; the wall follows
     *  the module, not the cell). */
    fun plainModules(): Set<Int> = ABSENT

    // ---- The honesty screen (§1.3) ----

    /**
     * The kid's honesty words, EXACTLY as §1.3 speaks them. This
     * text is pinned word for word by the suites; do not edit it
     * here without editing the design — the child reads this
     * screen to know exactly what the walls are.
     */
    const val HONESTY_KID: String =
        "Your grown-up can see: who your friends are, the things you share with everybody, " +
            "and anything you tap 'this feels bad' on. Your grown-up cannot see your private " +
            "talks with your friends. If you show them a talk by reporting it, then they can " +
            "see that talk. That's all. Nobody sneaks."

    /**
     * The same contract, worded for adults (§1.3: "The same
     * screen exists in the parent's dashboard, worded for
     * adults"). The same facts, no new promises: contacts, public
     * creations, and the child's own reports are visible; private
     * talks are not, unless the child shows one by reporting it.
     */
    const val HONESTY_PARENT: String =
        "You can see: who your child's friends are, the things your child shares with " +
            "everybody, and anything your child taps 'this feels bad' on. You cannot see " +
            "your child's private talks with their friends. If your child shows you a talk " +
            "by reporting it, then you can see that talk. That is all. Nobody sneaks."

    // ---- THIS FEELS BAD (§5) ----

    /** What a report can be about: the wire word and the plain
     *  words a kid reads. */
    val REPORT_KINDS: List<Pair<String, String>> = listOf(
        "talk" to "A talk",
        "creation" to "A making",
        "member" to "A person",
        "other" to "Something else",
    )

    /** The why a kid may add — or not. The tap alone is a
     *  complete report; a null why is sent as no why at all. */
    val REPORT_WHYS: List<Pair<String, String>> = listOf(
        "stranger" to "A stranger",
        "scares" to "It scares me",
        "mean" to "It is mean",
    )

    /** A report's stone, in plain words (§5): received → being
     *  looked at → done. Unknown words read as the first stone —
     *  a stone the app does not know is still a stone received. */
    fun stoneWords(state: String): String = when (state.trim().lowercase()) {
        "looking" -> "A grown-up is looking."
        "handled" -> "It is handled."
        else -> "We got it."
    }

    /** The one plain sentence over the kid's Table face. */
    const val TABLE_INTRO: String =
        "If something feels bad, tap the big button. A grown-up will look."

    /** The one plain sentence over the kid's Talk face. */
    const val TALK_INTRO: String =
        "You can talk with your family and your friends here. No one else can write to you here."

    /** The one plain sentence over the kid's Mail face. */
    const val MAIL_INTRO: String =
        "Letters here go only to your family and your friends. No outside addresses."

    /** The one plain sentence over the kid's Road face. */
    const val ROAD_NOTE: String =
        "Maps and routes work here. This phone sends no traffic probes in the family version."

    /**
     * One plain sentence per standing space, for the kid's grid
     * panels (the presentation law: every face explains itself
     * in one plain sentence, in simple words). Absent spaces
     * have no sentence — they have no face.
     */
    val PLAIN_NOTES: Map<Int, String> = mapOf(
        1 to "Talk with your family and your friends. No one else can write to you here.",
        2 to "Letters for your family and your friends only.",
        3 to "Your games and your shelves.",
        4 to "Things to learn, picked by a person.",
        5 to "Your three gifts. Only your family can see them.",
        7 to "Your pictures.",
        9 to "Books and works picked for kids stand here.",
        11 to "Films you pick to watch. Nothing plays on its own.",
        12 to "The one written stone of the kingdom.",
        13 to "Say when something feels bad. A grown-up will look.",
        18 to "Where you make things.",
        19 to "Your Book. Your good acts stand here as lit stones.",
        20 to "Music you pick to hear. Nothing plays on its own.",
        22 to "Dù sits here. She helps you.",
        28 to "Maps and the way to places.",
        30 to "Your apps, on one shelf.",
        32 to "Your files.",
        33 to "You, your gifts, and what your grown-up can see.",
    )
}
