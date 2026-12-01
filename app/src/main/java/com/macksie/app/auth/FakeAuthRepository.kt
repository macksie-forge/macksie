package com.macksie.app.auth

import com.macksie.app.security.DeviceKeyManager
import kotlinx.coroutines.delay

/**
 * Local stand-in for the server auth endpoints, so the activation flow can
 * be built and walked end-to-end before Dovecot/the activation endpoint
 * exist. Simulates the brief's semantics, not just its shapes:
 *
 * - Any code of 8+ characters "redeems" (the real one is 32 bytes of
 *   CSPRNG, SHA-256 at rest, single-use, 72 h expiry, /activate only).
 * - Password policy is the real local policy ([PasswordPolicy]).
 * - Completing activation generates the device keypair (the public half is
 *   what the server will record) and establishes the first session family.
 *
 * Nothing here is a credential store: passwords are checked against the
 * policy and then forgotten. The fake signs in whoever completes the flow.
 */
class FakeAuthRepository(
    private val sessionManager: SessionManager,
) : AuthRepository {

    /** The fake's memory of the first question's answer. */
    private var tongue: Tongue? = null
    private var wakeSecret: String? = null

    /** The fake's memory of this member's giving. */
    private var invitesGiven = 0
    private val invitedNames = mutableSetOf<String>()

    override suspend fun activate(
        username: String,
        activationCode: String,
    ): AuthRepository.ActivateResult {
        delay(SIMULATED_LATENCY_MS)
        val name = username.trim().lowercase()
        if (name.isEmpty()) {
            return AuthRepository.ActivateResult.Rejected("A name is required.")
        }
        if (activationCode.trim().length < MIN_CODE_LENGTH) {
            return AuthRepository.ActivateResult.Rejected("Not that word.")
        }
        return AuthRepository.ActivateResult.Accepted(
            ActivationTicket(
                accountName = name,
                ticketId = FakeSecrets.id(),
                expiresAtMillis = System.currentTimeMillis() + ACTIVATION_TTL_MS,
            )
        )
    }

    override suspend fun completeActivation(
        ticket: ActivationTicket,
        newPassword: String,
        backupEmail: String,
        claim: String?,
    ): AuthRepository.CompleteResult {
        delay(SIMULATED_LATENCY_MS)
        if (System.currentTimeMillis() > ticket.expiresAtMillis) {
            return AuthRepository.CompleteResult.Rejected("That word has expired. Ask for another.")
        }
        // The fake checks the sealed note's shape only — the real
        // Core verifies the seal, the spend, and the one-road rule.
        if (claim != null && claim.isNotBlank() && !claim.trim().startsWith("mkc1.")) {
            return AuthRepository.CompleteResult.Rejected("That sealed note does not read true.")
        }
        PasswordPolicy.check(newPassword, ticket.accountName)?.let {
            return AuthRepository.CompleteResult.Rejected(it)
        }
        if (!EMAIL_SHAPE.matches(backupEmail.trim())) {
            return AuthRepository.CompleteResult.Rejected("That email address does not read true.")
        }

        DeviceKeyManager.ensureKeyPair()

        val now = System.currentTimeMillis()
        val session = Session(
            accountName = ticket.accountName,
            tokens = SessionTokens(
                accessToken = FakeSecrets.token(),
                refreshToken = FakeSecrets.token(),
                familyId = FakeSecrets.id(),
                accessExpiresAtMillis = now + SessionLifetimes.ACCESS_MILLIS,
                refreshExpiresAtMillis = now + SessionLifetimes.REFRESH_MILLIS,
            ),
        )
        sessionManager.establish(session)
        return AuthRepository.CompleteResult.SignedIn(session)
    }

    override suspend fun login(
        username: String,
        password: String,
    ): AuthRepository.CompleteResult {
        delay(SIMULATED_LATENCY_MS)
        // The fake keeps no passwords; any plausible pair signs in locally.
        if (username.isBlank() || password.isEmpty()) {
            return AuthRepository.CompleteResult.Rejected("Name and password are both required.")
        }
        val now = System.currentTimeMillis()
        val session = Session(
            accountName = username.trim().lowercase(),
            tokens = SessionTokens(
                accessToken = FakeSecrets.token(),
                refreshToken = FakeSecrets.token(),
                familyId = FakeSecrets.id(),
                accessExpiresAtMillis = now + SessionLifetimes.ACCESS_MILLIS,
                refreshExpiresAtMillis = now + SessionLifetimes.REFRESH_MILLIS,
            ),
        )
        sessionManager.establish(session)
        return AuthRepository.CompleteResult.SignedIn(session)
    }

    override suspend fun logout() {
        sessionManager.logout()
    }

    override suspend fun currentTongue(): Tongue? {
        delay(SIMULATED_LATENCY_MS)
        return tongue
    }

    override suspend fun setTongue(tongue: Tongue): AuthRepository.TongueResult {
        delay(SIMULATED_LATENCY_MS)
        this.tongue = tongue
        return AuthRepository.TongueResult.Spoken(tongue)
    }

    override suspend fun inviteStanding(): AuthRepository.InviteStanding {
        delay(SIMULATED_LATENCY_MS)
        return AuthRepository.InviteStanding(
            used = invitesGiven,
            left = MAX_INVITES - invitesGiven,
        )
    }

    override suspend fun wakeStanding(): AuthRepository.WakeStanding {
        delay(SIMULATED_LATENCY_MS)
        val secret = wakeSecret ?: FakeSecrets.token().also { wakeSecret = it }
        return AuthRepository.WakeStanding(
            secret = secret,
            topic = null,
            baseUrl = null,
        )
    }

    override suspend fun invite(invitee: String): AuthRepository.InviteResult {
        delay(SIMULATED_LATENCY_MS)
        val name = invitee.trim().lowercase()
        if (name.isEmpty()) {
            return AuthRepository.InviteResult.Rejected("A name is required.")
        }
        if (name.contains(' ') || name.length > 64) {
            return AuthRepository.InviteResult.Rejected("A name is one word, and a short one.")
        }
        if (name in invitedNames) {
            return AuthRepository.InviteResult.Rejected(
                "The name '$name' is already spoken for."
            )
        }
        if (invitesGiven >= MAX_INVITES) {
            return AuthRepository.InviteResult.Rejected(
                "All three of your invites are already given."
            )
        }
        invitedNames += name
        invitesGiven++
        return AuthRepository.InviteResult.Given(
            invitee = name,
            code = FakeSecrets.token(),
            expiresAtMillis = System.currentTimeMillis() + ACTIVATION_TTL_MS,
        )
    }

    private companion object {
        /** Mirrors the Core's MAX_MEMBER_INVITES. */
        const val MAX_INVITES = 3
        const val SIMULATED_LATENCY_MS = 450L
        const val MIN_CODE_LENGTH = 8
        const val ACTIVATION_TTL_MS = 72L * 60 * 60 * 1000
        val EMAIL_SHAPE = Regex("^[^@\\s]+@[^@\\s]+\\.[^@\\s]+$")
    }
}
