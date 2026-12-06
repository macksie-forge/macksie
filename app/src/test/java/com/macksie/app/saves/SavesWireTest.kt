package com.macksie.app.saves

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * Run #15 lane B: the Game saves face — wire shapes parsed from
 * the real JSON, the fake road walked end to end, and the spec's
 * plain words pinned (including that no word claims a race works).
 */
class SavesWireTest {

    @Test
    fun gamesParseFromTheWire() {
        val games = SavesWire.parseGames(
            JSONObject("""{"games":[{"id":"mario-kart-8-wiiu","name":"Mario Kart 8","platform":"Wii U (Cemu)","emulator":"Cemu"}]}"""),
        )
        assertEquals(1, games.size)
        assertEquals("mario-kart-8-wiiu", games[0].id)
        assertEquals("Mario Kart 8", games[0].name)
        assertEquals("Wii U (Cemu)", games[0].platform)
        assertEquals("Cemu", games[0].emulator)
    }

    @Test
    fun statusParsesAndSavedWordsCarryTheFacts() {
        val statuses = SavesWire.parseStatus(
            JSONObject("""{"games":[{"game_id":"mario-kart-8-wiiu","has_save":true,"stamp":1796000000,"origin_device":"megadesk","file_count":3,"total_bytes":2048,"backups":2,"cemu_found":true}]}"""),
        )
        assertEquals(1, statuses.size)
        assertTrue(statuses[0].hasSave)
        assertTrue(statuses[0].cemuFound)
        val words = SavesWords.savedWords(statuses[0])
        assertTrue(words.startsWith("Progress saved "))
        assertTrue(words.contains("From: megadesk."))
        assertTrue(words.contains("3 files, kept in sync automatically."))
    }

    @Test
    fun statusWithoutDeviceFallsBackToPlainWords() {
        val status = SaveStatus(gameId = "g", hasSave = true, stamp = 1796000000, originDevice = null, fileCount = 1)
        assertTrue(SavesWords.savedWords(status).contains("From: one of your computers."))
        assertTrue(SavesWords.noSaveWords("Mario Kart 8").contains("Play Mario Kart 8 in Cemu"))
    }

    @Test
    fun backupsParseAndWordsCarryDateDeviceAndSize() {
        val backups = SavesWire.parseBackups(
            JSONObject("""{"backups":[{"id":"b1","stamp":1795900000,"origin_device":"minidesk","file_count":3,"total_bytes":2048}]}"""),
        )
        assertEquals(1, backups.size)
        val words = SavesWords.backupWords(backups[0])
        assertTrue(words.contains("From: minidesk"))
        assertTrue(words.contains("2 KB"))
    }

    @Test
    fun restoreBodyCarriesGameAndBackup() {
        val body = SavesWire.buildRestoreBody("mario-kart-8-wiiu", "b1")
        assertEquals("mario-kart-8-wiiu", body.getString("game_id"))
        assertEquals("b1", body.getString("backup_id"))
    }

    @Test
    fun multiplayerParsesEverySetupState() {
        for (state in listOf("no_cemu", "missing_console_files", "missing_account", "needs_pretendo_selected", "ready_unproven")) {
            val parsed = SavesWire.parseMultiplayer(
                JSONObject("""{"cemu_found":true,"settings_found":true,"online_enabled":false,"active_service_raw":null,"active_service_label":null,"otp_present":true,"seeprom_present":true,"account_present":true,"setup_state":"$state"}"""),
            )
            assertEquals(state, parsed.setupState)
            assertTrue(parsed.otpPresent)
        }
    }

    @Test
    fun multiplayerWordsMatchTheSpecPerState() {
        fun words(state: String) = SavesWords.multiplayerWords(MultiplayerStatus(setupState = state))
        assertTrue(words("no_cemu").contains("Cemu was not found on this computer"))
        assertTrue(words("missing_console_files").contains("otp.bin and seeprom.bin"))
        assertTrue(words("missing_account").contains("Pretendo account file"))
        assertTrue(words("needs_pretendo_selected").contains("point Cemu at Pretendo"))
        assertTrue(words("ready_unproven").contains("only counts as working once you have really signed in and raced"))
    }

    @Test
    fun noWordClaimsOnlinePlayWorks() {
        val all = listOf(
            SavesWords.INTRO, SavesWords.SPLIT_SCREEN, SavesWords.PRETENDO_EXPLAINER,
            SavesWords.PRETENDO_SELECTED,
        ) + listOf("no_cemu", "missing_console_files", "missing_account", "needs_pretendo_selected", "ready_unproven")
            .map { SavesWords.multiplayerWords(MultiplayerStatus(setupState = it)) }
        for (words in all) {
            assertFalse("must never claim online works: $words", words.contains("online play works"))
            assertFalse(words.contains("races work"))
        }
        assertTrue(SavesWords.SPLIT_SCREEN.contains("split-screen racing already works"))
    }

    @Test
    fun fakeRoadWalksRestoreSyncAndPretendo() = runBlocking {
        val repo = FakeSavesRepository()
        assertEquals("Mario Kart 8", repo.games()[0].name)
        assertTrue(repo.status()[0].hasSave)
        assertEquals(2, repo.backups("mario-kart-8-wiiu").size)
        assertEquals("Sync asked for.", repo.syncNow())
        repo.restore("mario-kart-8-wiiu", "backup-1")
        assertEquals(1_795_900_000L, repo.status()[0].stamp)
        val after = repo.selectPretendo()
        assertEquals("ready_unproven", after.setupState)
        assertTrue(repo.calls.contains("restore:mario-kart-8-wiiu:backup-1"))
        assertTrue(repo.calls.contains("select-pretendo"))
    }

    @Test
    fun specWordsStand() {
        assertEquals("Game saves", SavesWords.TITLE)
        assertTrue(SavesWords.INTRO.contains("the newest progress wins"))
        assertTrue(SavesWords.INTRO.contains("personal account, maxwell"))
        assertTrue(SavesWords.INTRO.contains("activate maxwell"))
        assertTrue(SavesWords.INTRO.contains("Knight is a public account"))
        assertEquals("Older saves kept for you", SavesWords.BACKUPS_HEADING)
        assertTrue(SavesWords.RESTORE_CONFIRM.contains("kept as a backup first"))
        assertEquals("That save is now your current progress.", SavesWords.RESTORED)
        assertTrue(SavesWords.PRETENDO_EXPLAINER.contains("never share them"))
    }
}
