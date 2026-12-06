package com.macksie.app.saves

import kotlinx.coroutines.delay

/** The sandbox game-saves road: one wired game with a save, two
 *  kept backups, and a multiplayer state the tests can set. */
class FakeSavesRepository(
    private var gamesList: List<SaveGame> = listOf(
        SaveGame("mario-kart-8-wiiu", "Mario Kart 8", "Wii U (Cemu)", "Cemu"),
    ),
    private var statuses: List<SaveStatus> = listOf(
        SaveStatus(
            gameId = "mario-kart-8-wiiu", hasSave = true, stamp = 1_796_000_000L,
            originDevice = "megadesk", fileCount = 3, totalBytes = 2048, backups = 2,
            cemuFound = true,
        ),
    ),
    private var backupList: List<SaveBackup> = listOf(
        SaveBackup("backup-1", 1_795_900_000L, "minidesk", 3, 2048),
        SaveBackup("backup-2", 1_795_800_000L, null, 3, 1900),
    ),
    private var multiplayerStatus: MultiplayerStatus = MultiplayerStatus(
        cemuFound = true, settingsFound = true, otpPresent = true,
        seepromPresent = true, accountPresent = true,
        setupState = "needs_pretendo_selected",
    ),
) : SavesRepository {

    val calls = mutableListOf<String>()

    override suspend fun games(): List<SaveGame> {
        delay(10); calls.add("games"); return gamesList
    }

    override suspend fun status(): List<SaveStatus> {
        delay(10); calls.add("status"); return statuses
    }

    override suspend fun backups(gameId: String): List<SaveBackup> {
        delay(10); calls.add("backups:$gameId"); return backupList
    }

    override suspend fun restore(gameId: String, backupId: String) {
        delay(10); calls.add("restore:$gameId:$backupId")
        val backup = backupList.firstOrNull { it.id == backupId } ?: return
        statuses = statuses.map {
            if (it.gameId == gameId) it.copy(
                hasSave = true, stamp = backup.stamp,
                originDevice = backup.originDevice,
                fileCount = backup.fileCount, totalBytes = backup.totalBytes,
            ) else it
        }
    }

    override suspend fun syncNow(): String? {
        delay(10); calls.add("sync-now"); return "Sync asked for."
    }

    override suspend fun multiplayer(): MultiplayerStatus {
        delay(10); calls.add("multiplayer"); return multiplayerStatus
    }

    override suspend fun selectPretendo(): MultiplayerStatus {
        delay(10); calls.add("select-pretendo")
        multiplayerStatus = multiplayerStatus.copy(
            setupState = "ready_unproven", onlineEnabled = true,
            activeServiceRaw = "pretendo", activeServiceLabel = "Pretendo",
        )
        return multiplayerStatus
    }
}
