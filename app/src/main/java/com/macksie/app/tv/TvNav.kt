package com.macksie.app.tv

/**
 * The TV face's remote-first logic, kept free of Android so it can be
 * proved by plain unit tests: which rooms the big screen has, in what
 * order, how the D-pad moves across a grid, and what Back does.
 */

/** The rooms of the TV face. Canonical names only. */
enum class TvRoom(val title: String, val needsMember: Boolean) {
    HOME("Macksie", false),
    AERIAL("Aerial", false),
    PHOTOS("Photos", true),
    FILES("Files", true),
    IVY("Ivy", true),
    HARP("Harp", true),
    USB("USB", false),
    KEEP("Keep", false),
    SIGN_IN("Sign in", false),
}

object TvNav {
    /** The tiles on the TV home, in reading order (left to right, top to bottom). */
    val homeTiles: List<TvRoom> = listOf(
        TvRoom.AERIAL, TvRoom.PHOTOS, TvRoom.FILES,
        TvRoom.IVY, TvRoom.HARP, TvRoom.USB,
    )

    const val HOME_COLUMNS = 3

    enum class Key { UP, DOWN, LEFT, RIGHT }

    /**
     * Where the focus goes from [index] in a grid of [count] cells that is
     * [columns] wide. Moving past an edge stays put (no wrap, no trap: the
     * focus is never lost and never jumps to a far corner); a short last row
     * clamps to its last cell when moving down into it.
     */
    fun move(index: Int, key: Key, count: Int, columns: Int): Int {
        if (count <= 0) return 0
        val at = index.coerceIn(0, count - 1)
        val row = at / columns
        val col = at % columns
        return when (key) {
            Key.LEFT -> if (col == 0) at else at - 1
            Key.RIGHT -> if (col == columns - 1 || at + 1 >= count) at else at + 1
            Key.UP -> if (row == 0) at else at - columns
            Key.DOWN -> {
                val below = at + columns
                when {
                    below < count -> below
                    // A short last row: land on its last cell if one lies below this column's row.
                    (row + 1) * columns < count -> count - 1
                    else -> at
                }
            }
        }
    }

    /** What Back does from [room]: every room leads home, home leaves the app. */
    fun back(room: TvRoom): TvRoom? = if (room == TvRoom.HOME) null else TvRoom.HOME

    /** A room that needs a member and is asked for without one goes to sign-in. */
    fun resolve(room: TvRoom, signedIn: Boolean): TvRoom =
        if (room.needsMember && !signedIn) TvRoom.SIGN_IN else room

    /** The channel list is long; paging by a screenful keeps the remote quick. */
    fun page(index: Int, count: Int, pageSize: Int, down: Boolean): Int {
        if (count <= 0) return 0
        val next = if (down) index + pageSize else index - pageSize
        return next.coerceIn(0, count - 1)
    }
}
