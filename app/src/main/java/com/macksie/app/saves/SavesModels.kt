package com.macksie.app.saves

import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * GAME SAVES — the member's wired games and their synced progress
 * (run #15, Lane B: the Android face). The Core serves it at:
 *
 *   GET  /api/v1/saves/games                       -> {games:[{id,name,platform,emulator}]}
 *   GET  /api/v1/saves/status                      -> {games:[{game_id,has_save,stamp,origin_device,file_count,total_bytes,backups,cemu_found}]}
 *   GET  /api/v1/saves/backups?game=<id>           -> {backups:[{id,stamp,origin_device,file_count,total_bytes}]}
 *   POST /api/v1/saves/restore {game_id, backup_id}
 *   POST /api/v1/saves/sync-now                    -> status + note
 *   GET  /api/v1/saves/multiplayer                 -> {cemu_found,settings_found,online_enabled,active_service_raw,active_service_label,otp_present,seeprom_present,account_present,setup_state}
 *   POST /api/v1/saves/multiplayer/select-pretendo
 *
 * (The task contract names these roads as /saves/...; every member
 * road in this app rides under /api/v1, exactly as the Bank road is
 * /api/v1/bank/info — see the contract note in the lane report.)
 * Times are unix seconds. Parsed null-tolerantly, house style.
 * Nothing here claims online play works: the multiplayer words say
 * what Macksie can check, and no more.
 */

data class SaveGame(
    val id: String,
    val name: String,
    val platform: String = "",
    val emulator: String = "",
)

data class SaveStatus(
    val gameId: String,
    val hasSave: Boolean = false,
    val stamp: Long = 0L,
    val originDevice: String? = null,
    val fileCount: Int = 0,
    val totalBytes: Long = 0L,
    val backups: Int = 0,
    val cemuFound: Boolean = false,
)

data class SaveBackup(
    val id: String,
    val stamp: Long = 0L,
    val originDevice: String? = null,
    val fileCount: Int = 0,
    val totalBytes: Long = 0L,
)

data class MultiplayerStatus(
    val cemuFound: Boolean = false,
    val settingsFound: Boolean = false,
    val onlineEnabled: Boolean = false,
    val activeServiceRaw: String? = null,
    val activeServiceLabel: String? = null,
    val otpPresent: Boolean = false,
    val seepromPresent: Boolean = false,
    val accountPresent: Boolean = false,
    val setupState: String = "no_cemu",
)

/** Plain words for the face, pinned by the suites. The wording is
 *  the run #15 spec; layout may adapt, the words may not drift. */
object SavesWords {
    const val TITLE = "Game saves"
    const val INTRO =
        "Games wired for save sync keep your progress the same on all your own computers and your phone. " +
            "Play on any of them; the newest progress wins, and the progress it replaces is kept for you below." +
            "Save sync runs under your personal account, maxwell: your saves start syncing after you activate maxwell on this device. Knight is a public account and does not carry your saves."
    const val SYNC_NOW = "Sync now"
    const val BACKUPS_HEADING = "Older saves kept for you"
    const val RESTORE_BUTTON = "Put this save back"
    const val RESTORE_CONFIRM =
        "This replaces your current progress. Your current progress is kept as a backup first."
    const val RESTORED = "That save is now your current progress."
    const val NO_BACKUPS = "No older saves are kept yet."
    const val LOAD_FAILED = "Game saves could not be read just now. Check your connection and try again."
    const val TRY_AGAIN = "Try again"
    const val CEMU_NOT_FOUND = "Cemu was not found on this computer"
    const val MULTIPLAYER_HEADING = "Playing Mario Kart 8 with other people"
    const val SPLIT_SCREEN =
        "On one screen: split-screen racing already works — up to four players on one machine, no setup needed."
    const val PRETENDO_EXPLAINER =
        "Online races run on Pretendo, a free fan-run service that replaced Nintendo's closed one. " +
            "Cemu needs two things only you can give it: your own Pretendo account (called a PNID), made on a real Wii U you own, " +
            "and a small set of files copied from that same Wii U with the free Dumpling tool. " +
            "Those files are your console's identity — Macksie cannot make them for you, and you should never share them or use anyone else's."
    const val SELECT_PRETENDO = "Point Cemu at Pretendo"
    const val PRETENDO_SELECTED =
        "Done — restart Cemu, then open Mario Kart 8 and sign in with your PNID. " +
            "Macksie cannot promise a race works until you have actually played one."

    fun noSaveWords(gameName: String): String =
        "No save found yet. Play $gameName in Cemu on one of your computers and your progress will appear here."

    fun savedWords(status: SaveStatus): String {
        val from = status.originDevice?.takeIf { it.isNotBlank() } ?: "one of your computers"
        return "Progress saved ${formatStamp(status.stamp)}. From: $from. " +
            "${status.fileCount} files, kept in sync automatically."
    }

    fun backupWords(backup: SaveBackup): String {
        val from = backup.originDevice?.takeIf { it.isNotBlank() } ?: "one of your computers"
        return "${formatStamp(backup.stamp)} · From: $from · ${formatBytes(backup.totalBytes)}"
    }

    /** The live multiplayer status line, in words per setup_state.
     *  Never claims a race works. */
    fun multiplayerWords(status: MultiplayerStatus): String = when (status.setupState) {
        "missing_console_files" ->
            "This computer's Cemu does not have the console files yet (otp.bin and seeprom.bin from your Wii U)."
        "missing_account" ->
            "Console files are in place. The Pretendo account file from your Wii U is still missing."
        "needs_pretendo_selected" ->
            "Console files and account are in place. One step left: point Cemu at Pretendo."
        "ready_unproven" ->
            "Everything Macksie can check is in place and Cemu is pointed at Pretendo. " +
                "It still only counts as working once you have really signed in and raced — Macksie has not seen that yet."
        else ->
            "Cemu was not found on this computer, so online setup cannot be checked here."
    }

    private val stampFormat: DateTimeFormatter =
        DateTimeFormatter.ofPattern("d MMMM yyyy 'at' HH:mm", Locale.ENGLISH)

    fun formatStamp(stampSeconds: Long): String {
        if (stampSeconds <= 0) return "an unknown time"
        return stampFormat.format(Instant.ofEpochSecond(stampSeconds).atZone(ZoneId.systemDefault()))
    }

    fun formatBytes(bytes: Long): String = when {
        bytes < 1024 -> "$bytes bytes"
        bytes < 1024 * 1024 -> "${bytes / 1024} KB"
        else -> String.format(Locale.ENGLISH, "%.1f MB", bytes / (1024.0 * 1024.0))
    }
}

object SavesWire {
    fun parseGames(root: JSONObject): List<SaveGame> {
        val array = root.optJSONArray("games") ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            val json = array.optJSONObject(i) ?: return@mapNotNull null
            val id = json.optString("id")
            if (id.isBlank()) null else SaveGame(
                id = id,
                name = json.optString("name").ifBlank { id },
                platform = json.optString("platform"),
                emulator = json.optString("emulator"),
            )
        }
    }

    fun parseStatus(root: JSONObject): List<SaveStatus> {
        val array = root.optJSONArray("games") ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            val json = array.optJSONObject(i) ?: return@mapNotNull null
            val gameId = json.optString("game_id")
            if (gameId.isBlank()) null else SaveStatus(
                gameId = gameId,
                hasSave = json.optBoolean("has_save", false),
                stamp = json.optLong("stamp", 0L),
                originDevice = if (json.isNull("origin_device")) null
                    else json.optString("origin_device").takeIf { it.isNotBlank() },
                fileCount = json.optInt("file_count", 0),
                totalBytes = json.optLong("total_bytes", 0L),
                backups = json.optInt("backups", 0),
                cemuFound = json.optBoolean("cemu_found", false),
            )
        }
    }

    fun parseBackups(root: JSONObject): List<SaveBackup> {
        val array = root.optJSONArray("backups") ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            val json = array.optJSONObject(i) ?: return@mapNotNull null
            val id = json.optString("id")
            if (id.isBlank()) null else SaveBackup(
                id = id,
                stamp = json.optLong("stamp", 0L),
                originDevice = if (json.isNull("origin_device")) null
                    else json.optString("origin_device").takeIf { it.isNotBlank() },
                fileCount = json.optInt("file_count", 0),
                totalBytes = json.optLong("total_bytes", 0L),
            )
        }
    }

    fun parseMultiplayer(root: JSONObject): MultiplayerStatus = MultiplayerStatus(
        cemuFound = root.optBoolean("cemu_found", false),
        settingsFound = root.optBoolean("settings_found", false),
        onlineEnabled = root.optBoolean("online_enabled", false),
        activeServiceRaw = if (root.isNull("active_service_raw")) null
            else root.optString("active_service_raw").takeIf { it.isNotBlank() },
        activeServiceLabel = if (root.isNull("active_service_label")) null
            else root.optString("active_service_label").takeIf { it.isNotBlank() },
        otpPresent = root.optBoolean("otp_present", false),
        seepromPresent = root.optBoolean("seeprom_present", false),
        accountPresent = root.optBoolean("account_present", false),
        setupState = root.optString("setup_state").ifBlank { "no_cemu" },
    )

    fun buildRestoreBody(gameId: String, backupId: String): JSONObject =
        JSONObject().put("game_id", gameId).put("backup_id", backupId)

    /** The sync-now answer: the refreshed status list plus the
     *  road's own note, when it sends one. */
    fun parseSyncNote(root: JSONObject): String? =
        if (root.isNull("note")) null else root.optString("note").takeIf { it.isNotBlank() }
}
