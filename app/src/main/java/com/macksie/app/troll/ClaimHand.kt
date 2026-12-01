package com.macksie.app.troll

/**
 * The hand between the Bridge and the door (APP-OPEN-WORLD.md
 * Slice 4): a revealed claim, carried across the app in memory
 * only, from the mask's porch to the member door's threshold.
 *
 * A claim token is shown exactly once by the entrance, and the
 * website's law rides with it in-app: the token is never written
 * to disk, never put in a store, never logged. It lives here —
 * one process's memory — between the reveal and the door, and
 * [take] spends the hand: whoever asks second finds it empty.
 * If the app dies first, the token dies with it, exactly as a
 * browser tab closing on the website takes its one look with it;
 * the claim's record at the entrance still stands, marked shown.
 */
object ClaimHand {
    @Volatile
    private var held: String? = null

    /** The Bridge lays the freshly revealed token in the hand. */
    fun place(token: String) {
        held = token
    }

    /** The door takes it — once. */
    fun take(): String? {
        val token = held
        held = null
        return token
    }

    /** Whether a token rides in the hand right now. */
    fun holding(): Boolean = held != null
}
