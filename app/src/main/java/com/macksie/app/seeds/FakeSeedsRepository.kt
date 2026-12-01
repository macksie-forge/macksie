package com.macksie.app.seeds

/**
 * Offline stand-in holding knight's founding seeds for dame (the DRAFT
 * texts of SEEDING.md §6), so the antechamber can be walked with no
 * server at all. State lives in memory: answer all three and the door
 * opens, with board ids invented on the spot. The real transport is
 * [HttpSeedsRepository]; this exists for previews and dead-server days.
 * Like the real one, it answers for whoever is "signed in" — there is
 * only the one founding set here.
 */
class FakeSeedsRepository : SeedsRepository {

    private val seeds = mutableListOf(
        Seed(
            seedId = "fake-seed-time",
            gift = Gift.TIME,
            declaration = "I give my hours.\n\n" +
                "This place was built by hand, and my hands stay on it. I mend what " +
                "breaks, I carry what is heavy, I come when I am called.\n\n" +
                "That is my time. It is already yours.",
            question = "Where will your hours go?",
            answer = null,
        ),
        Seed(
            seedId = "fake-seed-talent",
            gift = Gift.TALENT,
            declaration = "I give my craft.\n\n" +
                "Machines, games, broken things — I take them apart, and they work " +
                "again. What these hands have learned, this place may use.\n\n" +
                "That is my talent. It is already yours.",
            question = "What can your hands do?",
            answer = null,
        ),
        Seed(
            seedId = "fake-seed-treasure",
            gift = Gift.TREASURE,
            declaration = "I give my treasure.\n\n" +
                "Three dollars of my own coin — real coin, on the chain, where anyone " +
                "can see it — is planted first in the Bank of this kingdom. It is " +
                "small. A seed is not a vault.\n\n" +
                "That is my treasure. It is already yours.",
            question = "What is your treasure — the thing you would plant first?",
            answer = null,
        ),
    )

    override suspend fun placement(): Placement? =
        if (seeds.all { it.answer != null }) SAMPLE_PLACEMENT else null

    override suspend fun entryState(): EntryState = when {
        seeds.all { it.answer != null } -> EntryState.ENTERED
        else -> EntryState.SEEDED
    }

    override suspend fun pendingSeeds(): List<Seed> =
        if (seeds.any { it.answer == null }) {
            seeds.toList()
        } else {
            emptyList()
        }

    override suspend fun answer(
        seedId: String,
        kind: AnswerKind,
        body: String,
    ): AnswerOutcome {
        val index = seeds.indexOfFirst { it.seedId == seedId }
        require(index >= 0) { "That seed is not part of the waiting set" }
        require(seeds[index].answer == null) { "That seed already holds its answer" }
        seeds[index] = seeds[index].copy(
            answer = SeedAnswer(kind, body, System.currentTimeMillis()),
        )
        val answered = seeds.count { it.answer != null }
        val entered = answered == seeds.size
        return AnswerOutcome(
            state = if (entered) EntryState.ENTERED else EntryState.SEEDED,
            answered = answered,
            total = seeds.size,
            boards = if (entered) {
                seeds.map { SeedBoard(it.gift, "fake-board-${it.gift.name.lowercase()}") }
            } else {
                emptyList()
            },
            placement = if (entered) SAMPLE_PLACEMENT else null,
        )
    }

    private companion object {
        /** The founding shape, for offline walks of the ritual. */
        val SAMPLE_PLACEMENT = Placement(
            leaning = listOf("keeping", "hands", "coin"),
            firstSpaces = listOf(1, 18, 20),
            centreShade = "gold",
            sentence = "Your hours keep, your hands make, your treasure is coin. " +
                "The butterfly wakes on its right wing.",
        )
    }
}
