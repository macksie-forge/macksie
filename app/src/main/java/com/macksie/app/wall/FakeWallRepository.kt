package com.macksie.app.wall

import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow

/**
 * The sandbox Wall: the whole W1 road walked locally, in
 * the Core's own shapes — the shelf of four kingdom kits
 * (the Road bound to space 28, the Sentry to space 27, the
 * Channels to their door, Kingdom Kart to its board), all
 * installed at first (the Core's default), the take and the
 * remove answering with the installed set whole, and a Kart
 * board whose nights the server saw: races counted, no
 * standings invented.
 */
class FakeWallRepository : WallRepository {

    private val installed = MutableStateFlow(WallRepository.DEFAULT_INSTALLED)

    override val installedKits: StateFlow<Set<String>> = installed

    private val kits: List<WallKit> = listOf(
        WallKit(
            id = "channels",
            name = "The Channels",
            oneWord = "Channels",
            sigil = "❧",
            version = "1.0",
            maker = "kingdom",
            tier = "kingdom",
            tierWords = "A kingdom kit. The kingdom itself made it and keeps it.",
            open = true,
            price = "Free. Kingdom kits are never sold.",
            binding = KitBinding.ChannelsDoor,
            label = KitLabel(
                does = listOf("Plays your own television from a source you bring."),
                permissions = emptyList(),
                talks = "The entrance's gate, and the source you bring.",
                keeps = "Your codes, on this phone only.",
                updates = "With the kingdom's own updates.",
                uninstall = "Take it off and the Channels door rests. Your codes stay on this phone.",
            ),
            publishedAt = 1_796_100_000L,
            fingerprint = "c11a",
        ),
        WallKit(
            id = "road",
            name = "The Road",
            oneWord = "Road",
            sigil = "➤",
            version = "1.0",
            maker = "kingdom",
            tier = "kingdom",
            tierWords = "A kingdom kit. The kingdom itself made it and keeps it.",
            open = true,
            price = "Free. Kingdom kits are never sold.",
            binding = KitBinding.Space(28),
            label = KitLabel(
                does = listOf("Shows the way, from region packs on this phone."),
                permissions = listOf(
                    KitPermission("Where you are", "To show the way from here."),
                ),
                talks = "No one. The road never phones a cloud.",
                keeps = "The region packs on this phone.",
                updates = "With the kingdom's own updates.",
                uninstall = "Take it off and the Road rests. Your packs stay on this phone.",
            ),
            publishedAt = 1_796_300_000L,
            fingerprint = "r22b",
        ),
        WallKit(
            id = "kart",
            name = "Kingdom Kart",
            oneWord = "Kart",
            sigil = "🏁",
            version = "1.0",
            maker = "kingdom",
            tier = "kingdom",
            tierWords = "A kingdom kit. The kingdom itself made it and keeps it.",
            open = true,
            price = "Free. Kingdom kits are never sold.",
            binding = KitBinding.KartBoard,
            label = KitLabel(
                does = listOf("Keeps the racing board: every night, every race, every winner."),
                permissions = emptyList(),
                talks = "The kingdom's game server.",
                keeps = "Nothing on this phone. The board stands on the server.",
                updates = "With the kingdom's own updates.",
                uninstall = "Take it off and the Kart door rests. The board keeps its nights.",
            ),
            publishedAt = 1_796_200_000L,
            fingerprint = "k33c",
        ),
        WallKit(
            id = "sentry",
            name = "The Sentry",
            oneWord = "Sentry",
            sigil = "◎",
            version = "1.0",
            maker = "kingdom",
            tier = "kingdom",
            tierWords = "A kingdom kit. The kingdom itself made it and keeps it.",
            open = true,
            price = "Free. Kingdom kits are never sold.",
            binding = KitBinding.Space(27),
            label = KitLabel(
                does = listOf("Shows where your people are, and who can see where you are."),
                permissions = listOf(
                    KitPermission("Where you are", "To share it with your circle, only when you turn it on."),
                ),
                talks = "Your home Core, and no one else.",
                keeps = "Nothing on this phone. Your standing stands on the Core.",
                updates = "With the kingdom's own updates.",
                uninstall = "Take it off and the Sentry rests. Sharing stops with it.",
            ),
            publishedAt = 1_796_400_000L,
            fingerprint = "s44d",
        ),
    )

    override suspend fun shelf(): WallShelf {
        delay(30)
        return WallShelf(
            kits = kits,
            installed = installed.value,
            indexHash = "fake-index",
        )
    }

    override suspend fun refreshInstalled() {
        delay(30)
    }

    override suspend fun install(kit: String): Set<String> {
        delay(30)
        val next = installed.value + kit
        installed.value = next
        return next
    }

    override suspend fun remove(kit: String): Set<String> {
        delay(30)
        val next = installed.value - kit
        installed.value = next
        return next
    }

    override suspend fun kartBoard(): KartAnswer {
        delay(30)
        return KartAnswer.Board(
            nights = listOf(
                KartNight(
                    date = "2026-11-29",
                    id = "night-2026-11-29",
                    raceCount = 0L,
                    standings = emptyList(),
                    winner = null,
                ),
                KartNight(
                    date = "2026-11-28",
                    id = "night-2026-11-28",
                    raceCount = 0L,
                    standings = emptyList(),
                    winner = null,
                ),
            ),
            trackNames = emptyList(),
        )
    }
}
