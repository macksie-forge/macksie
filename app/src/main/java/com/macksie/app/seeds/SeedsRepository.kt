package com.macksie.app.seeds

/**
 * The seeding door (SEEDING.md). An inviter plants exactly three seeds —
 * one per gift — and the invitee sits in the antechamber until all three
 * are answered. The third answer founds the three gift boards in the
 * commons and the member's entry state becomes ENTERED.
 *
 * Entry state is the server's word, derived from the member's seed
 * sets: an open set means SEEDED, a completed set means ENTERED, and no
 * set at all means UNSEEDED (no gate — the founder, or not yet invited).
 *
 * Every call acts on the *signed-in member*: identity rides the
 * session, never a name in a request (SEEDING.md §8, closed), so this
 * interface takes no member argument — there is no way to ask about
 * anyone else.
 */
enum class Gift(val label: String, val tongueWord: String, val numeral: String) {
    TIME("TIME", "Shí", "I"),
    TALENT("TALENT", "Tálanton", "II"),
    TREASURE("TREASURE", "Kaspu", "III");

    companion object {
        fun fromWire(raw: String): Gift? =
            entries.firstOrNull { it.name.equals(raw, ignoreCase = true) }
    }
}

/** Text works end to end. Audio/video are in the model from the start;
 *  capture arrives with the Talk build. */
enum class AnswerKind {
    TEXT, AUDIO, VIDEO;

    companion object {
        fun fromWire(raw: String): AnswerKind? =
            entries.firstOrNull { it.name.equals(raw, ignoreCase = true) }
    }
}

enum class EntryState {
    UNSEEDED, SEEDED, ENTERED,

    /** The seeds service could not be reached or spoke nonsense. The
     *  root treats this as open in dev (SEEDING.md §7) so a stopped dev
     *  server never bricks the founder's own phone. */
    UNKNOWN;

    companion object {
        fun fromWire(raw: String): EntryState =
            entries.firstOrNull { it.name.equals(raw, ignoreCase = true) } ?: UNKNOWN
    }
}

data class SeedAnswer(
    val kind: AnswerKind,
    val body: String,
    val answeredAtMillis: Long,
)

data class Seed(
    val seedId: String,
    val gift: Gift,
    /** The inviter's gift, declared. */
    val declaration: String,
    /** The inviter's one question. */
    val question: String,
    val answer: SeedAnswer?,
)

data class SeedBoard(
    val gift: Gift,
    val topicId: String,
)

/**
 * The member's placement, written by the Core at the third answer:
 * the three leans (in gift order), the spaces that wake first on
 * the butterfly, the centre's shade, and the one sentence spoken
 * over them in the antechamber. Placement is a shape, not a score:
 * it locks nothing and ranks nobody, and it never changes.
 */
data class Placement(
    val leaning: List<String>,
    val firstSpaces: List<Int>,
    val centreShade: String,
    val sentence: String,
)

data class AnswerOutcome(
    val state: EntryState,
    val answered: Int,
    val total: Int,
    val boards: List<SeedBoard>,
    /** The placement, present only on the answer that opens the door. */
    val placement: Placement? = null,
)

interface SeedsRepository {
    /** The signed-in member's derived entry state. Throws on transport failure. */
    suspend fun entryState(): EntryState

    /** The seeds still waiting for the signed-in member (empty if none wait). */
    suspend fun pendingSeeds(): List<Seed>

    /** The signed-in member's placement, once they have entered. */
    suspend fun placement(): Placement?

    /** Give an answer. The outcome says whether the door has opened. */
    suspend fun answer(
        seedId: String,
        kind: AnswerKind,
        body: String,
    ): AnswerOutcome
}
