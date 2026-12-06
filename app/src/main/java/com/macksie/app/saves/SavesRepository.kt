package com.macksie.app.saves

/**
 * The game-saves roads on the home Core. Every road rides the
 * member session and acts only on the caller's own saves.
 */
interface SavesRepository {
    suspend fun games(): List<SaveGame>
    suspend fun status(): List<SaveStatus>
    suspend fun backups(gameId: String): List<SaveBackup>
    suspend fun restore(gameId: String, backupId: String)
    /** Ask the Core to sync now; answers a note for the member
     *  (the road's own words), or null when it sends none. */
    suspend fun syncNow(): String?
    suspend fun multiplayer(): MultiplayerStatus
    suspend fun selectPretendo(): MultiplayerStatus
}
