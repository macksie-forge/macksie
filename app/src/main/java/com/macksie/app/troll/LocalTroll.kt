package com.macksie.app.troll

import com.macksie.app.auth.PasswordPolicy
import java.security.MessageDigest
import java.security.SecureRandom
import javax.crypto.SecretKeyFactory
import javax.crypto.spec.PBEKeySpec

/**
 * The phone's own troll (no-login build, founder order 2026-12-12).
 *
 * The app works with no login: the first time it opens, this phone
 * becomes a troll — a real, anonymous, local identity made with no
 * form and no network. Its permanent key is the fingerprint of the
 * device key, never the display name, so SAVING it (a name and a
 * password, nothing else) renames a label and moves no row: whatever
 * the troll made is still filed under the same key afterwards.
 *
 * This mirrors the shipped Core (`accounts/troll.rs`): the same
 * mask list, the same name rule, the same reserved names, the same
 * twelve-character password rule. A troll never holds a phone
 * number and a saved troll is not on the roundtable — saving an
 * account assigns no standing of any kind.
 */
class LocalTroll(
    private val prefs: TrollPrefs,
    /** The device key's public half, as the phone holds it. */
    private val devicePublicKey: () -> String,
    private val random: SecureRandom = SecureRandom(),
) {

    /** Who this phone is right now. */
    data class Standing(
        /** The permanent key: `troll:<mask>`. Data is filed under the fingerprint. */
        val key: String,
        val mask: String,
        /** Stable id derived from the device key; data lives under it. */
        val fingerprint: String,
        /** The name the person chose, once they have kept the troll. */
        val savedName: String?,
    ) {
        val saved: Boolean get() = savedName != null

        /** What the screen calls the person. */
        val displayName: String get() = savedName ?: mask
    }

    sealed interface KeepResult {
        data class Kept(val standing: Standing) : KeepResult
        data class Refused(val message: String) : KeepResult
    }

    /**
     * The standing, made on first call. No form, no network, under
     * a second; calling it again returns the same troll.
     */
    @Synchronized
    fun standing(): Standing {
        val fingerprint = fingerprintOf(devicePublicKey())
        var mask = prefs.get(MASK)
        if (mask == null || prefs.get(FINGERPRINT) != fingerprint) {
            // First run (or a new device key): a new troll. The old
            // saved name belonged to the old key and goes with it.
            mask = MASKS[random.nextInt(MASKS.size)]
            prefs.putAll(
                mapOf(
                    MASK to mask,
                    FINGERPRINT to fingerprint,
                    SAVED_NAME to null,
                    SALT to null,
                    HASH to null,
                )
            )
        }
        return Standing(
            key = "troll:$mask",
            mask = mask,
            fingerprint = fingerprint,
            savedName = prefs.get(SAVED_NAME),
        )
    }

    /**
     * Keep the troll: a name and a password. All five writes land
     * in ONE batch, so a kill mid-keep leaves either the troll or
     * the kept account, never half of one. Nothing else is asked.
     */
    @Synchronized
    fun keep(name: String, password: String): KeepResult {
        val before = standing()
        val clean = name.trim().lowercase()
        checkName(clean)?.let { return KeepResult.Refused(it) }
        PasswordPolicy.check(password, clean)?.let { return KeepResult.Refused(it) }
        val salt = ByteArray(16).also { random.nextBytes(it) }
        prefs.putAll(
            mapOf(
                SAVED_NAME to clean,
                SALT to hex(salt),
                HASH to hex(derive(password, salt)),
            )
        )
        return KeepResult.Kept(before.copy(savedName = clean))
    }

    /** Whether [password] is the kept account's password. */
    fun passwordFits(password: String): Boolean {
        val salt = prefs.get(SALT) ?: return false
        val hash = prefs.get(HASH) ?: return false
        return MessageDigest.isEqual(
            hex(derive(password, unhex(salt))).toByteArray(),
            hash.toByteArray(),
        )
    }

    companion object {
        const val MASK = "troll.mask"
        const val FINGERPRINT = "troll.fingerprint"
        const val SAVED_NAME = "troll.saved_name"
        const val SALT = "troll.salt"
        const val HASH = "troll.hash"

        /** A troll never holds a phone number (canon). */
        const val MAY_HOLD_PHONE_NUMBER = false

        /** Saving an account never seats anyone at the roundtable. */
        const val SAVE_GRANTS_ROUNDTABLE = false

        /** The masks, exactly as the Core draws them. */
        val MASKS = listOf(
            "bramble", "ember", "pebble", "thistle", "moth", "acorn", "fern", "lantern",
            "newt", "quill", "rook", "sorrel", "tansy", "willow", "yarrow", "burdock",
        )

        /** Names nobody may take by saving (Core `RESERVED_NAMES`). */
        val RESERVED_NAMES = setOf(
            "knight", "dame", "maxwell", "macksie", "muse", "admin", "founder", "keeper",
            "system", "troll", "klaus",
        )

        private const val PBKDF2_ROUNDS = 120_000

        /** Plain refusal, or null when the name will do (Core `check_saved_name`). */
        fun checkName(name: String): String? {
            val ok = name.length in 2..24 &&
                name.all { it in 'a'..'z' || it in '0'..'9' || it == '-' || it == '_' }
            if (!ok) return "A name is 2 to 24 letters or numbers, with no spaces."
            if (name in RESERVED_NAMES) return "That name is spoken for. Choose another."
            return null
        }

        fun fingerprintOf(devicePublicKey: String): String =
            hex(MessageDigest.getInstance("SHA-256").digest(devicePublicKey.toByteArray()))

        private fun derive(password: String, salt: ByteArray): ByteArray =
            SecretKeyFactory.getInstance("PBKDF2WithHmacSHA256")
                .generateSecret(PBEKeySpec(password.toCharArray(), salt, PBKDF2_ROUNDS, 256))
                .encoded

        private fun hex(bytes: ByteArray) = bytes.joinToString("") { "%02x".format(it) }
        private fun unhex(text: String) =
            ByteArray(text.length / 2) { text.substring(it * 2, it * 2 + 2).toInt(16).toByte() }
    }
}

/** A tiny key-value hand so the troll is testable without a phone. */
interface TrollPrefs {
    fun get(key: String): String?

    /** Writes every pair at once; a null value removes the key. */
    fun putAll(values: Map<String, String?>)
}

/** The phone's own SharedPreferences, written in one `apply`. */
class AndroidTrollPrefs(context: android.content.Context) : TrollPrefs {
    private val prefs = context.getSharedPreferences("macksie.troll", android.content.Context.MODE_PRIVATE)
    override fun get(key: String): String? = prefs.getString(key, null)
    override fun putAll(values: Map<String, String?>) {
        val edit = prefs.edit()
        values.forEach { (key, value) -> if (value == null) edit.remove(key) else edit.putString(key, value) }
        edit.commit()
    }
}
