package com.macksie.app.auth

import java.security.SecureRandom
import android.util.Base64

/**
 * The account door. Two operations exist in the test world:
 *
 * 1. **Activation** (brief §4.2): the founder issues a single-use activation
 *    code (not a login password). It redeems ONLY here: sets the first real
 *    password, records the backup email, marks the account active, and
 *    burns itself. It never produces a normal session at a login endpoint
 *    and cannot be used twice. Expiry: 72 h from issue.
 * 2. **Login**: username + password -> a fresh [Session] token family.
 *
 * Password rule (activation, change, reset — one rule everywhere):
 * minimum 12 characters, up to at least 64, no composition rules, no
 * periodic expiry, screened against a common-password blocklist plus the
 * context words (account name, the gate word, the service name).
 */
interface AuthRepository {

    sealed interface ActivateResult {
        /** Code accepted. No session yet: the password must be set first. */
        data class Accepted(val ticket: ActivationTicket) : ActivateResult
        data class Rejected(val message: String) : ActivateResult
    }

    sealed interface CompleteResult {
        data class SignedIn(val session: Session) : CompleteResult
        data class Rejected(val message: String) : CompleteResult
    }

    /** Step 1: present username + activation code. */
    suspend fun activate(username: String, activationCode: String): ActivateResult

    /**
     * Step 2+3: set the first password and record the backup email.
     *
     * [claim] is the Granted Bridge's sealed note (Slice 4), when
     * the new member carries one: a granted troll's `mkc1.` token,
     * laid on the account at its birth so the mask and the standing
     * ride in with them. Absent, activation is exactly as before —
     * and the same claim can still be laid on after entry, once,
     * through the centre.
     */
    suspend fun completeActivation(
        ticket: ActivationTicket,
        newPassword: String,
        backupEmail: String,
        claim: String? = null,
    ): CompleteResult

    suspend fun login(username: String, password: String): CompleteResult

    suspend fun logout()

    sealed interface TongueResult {
        data class Spoken(val tongue: Tongue) : TongueResult
        data class Rejected(val message: String) : TongueResult
    }

    /**
     * The signed-in member's tongue, read from `/accounts/me`: null
     * while "How do you speak?" is still unanswered. Throws on
     * transport failure, like the seeds door.
     */
    suspend fun currentTongue(): Tongue?

    /**
     * Answer the entry ritual's first question. The session names the
     * member — there is no way to speak for anyone else.
     */
    suspend fun setTongue(tongue: Tongue): TongueResult

    /**
     * How much of a member's giving stands: spent, and remaining.
     * A founding member's giving has no number — [left] is null
     * for them, and the panel speaks it that way.
     */
    data class InviteStanding(val used: Int, val left: Int?)

    sealed interface InviteResult {
        /**
         * The invite is given. [code] is the invitee's single-use
         * activation code, returned exactly once — the inviter's
         * hand carries it to the invitee, and it is shown nowhere
         * again.
         */
        data class Given(
            val invitee: String,
            val code: String,
            val expiresAtMillis: Long,
        ) : InviteResult

        data class Rejected(val message: String) : InviteResult
    }

    /**
     * The signed-in member's invite standing, read from
     * `/accounts/me`: how many of their invites are given and how
     * many remain — for a founding member the remainder is
     * unnumbered (null). Throws on transport failure, like the tongue.
     */
    suspend fun inviteStanding(): InviteStanding

    /**
     * Give one of the member's invites to a new name. The session
     * names the giver — there is no way to spend another member's
     * invites. The Core enforces the rest: only the entered may
     * invite, the name must be free and well-formed, and three
     * invites is the whole of a member's giving — a founding
     * member's giving is unnumbered.
     */
    suspend fun invite(invitee: String): InviteResult

    /**
     * The member's wake standing: the three things the phone
     * needs to hold its ntfy subscription (see the wake package).
     * All read from `/accounts/me`, all the member's own.
     */
    data class WakeStanding(
        /** The secret seeding the topic; null only if undrawn. */
        val secret: String?,
        /** The topic as the Core derives it (the phone re-derives it too). */
        val topic: String?,
        /** The base the Core knocks on; null while the house publishes no wakes. */
        val baseUrl: String?,
        /** The wake house's credential, handed by the Core to the
         *  member's own session (run 9, audit alarm A-2): the locked
         *  wake house denies everyone by default, and the phone
         *  presents this token on its subscription. Null while the
         *  house runs open. Never stored in the app or its code —
         *  it arrives with `/accounts/me` and rides the session. */
        val authToken: String? = null,
    )

    /**
     * The signed-in member's wake standing, read from
     * `/accounts/me`. The call itself draws the secret if it is
     * the first — the Core draws on first need. Throws on
     * transport failure, like the tongue.
     */
    suspend fun wakeStanding(): WakeStanding
}

/** Server-issued handle for an in-flight activation; dies with the flow. */
data class ActivationTicket(
    val accountName: String,
    val ticketId: String,
    val expiresAtMillis: Long,
)

/** Local password policy, mirrored server-side when the real backend lands. */
object PasswordPolicy {
    const val MIN_LENGTH = 12
    const val MAX_LENGTH = 128

    private val BLOCKLIST = setOf(
        "password", "password123", "123456789012", "qwertyuiop12",
        "letmein12345", "macksie", "macksie.com", "klaus",
        "knight", "dame", "butterfly",
    )

    /** Returns a plain, kind error message, or null if the password passes. */
    fun check(candidate: String, accountName: String): String? {
        val folded = candidate.lowercase()
        return when {
            candidate.length < MIN_LENGTH -> "At least $MIN_LENGTH characters."
            candidate.length > MAX_LENGTH -> "At most $MAX_LENGTH characters."
            folded in BLOCKLIST -> "That word is too well known. Choose another."
            folded == accountName.lowercase() -> "Not your own name. Choose another."
            else -> null
        }
    }
}

/** CSPRNG token material for the fake layer. The server does this for real. */
object FakeSecrets {
    private val random = SecureRandom()
    fun token(): String {
        val bytes = ByteArray(32)
        random.nextBytes(bytes)
        return Base64.encodeToString(bytes, Base64.URL_SAFE or Base64.NO_WRAP or Base64.NO_PADDING)
    }

    fun id(): String = token().take(22)
}
