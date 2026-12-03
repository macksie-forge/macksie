package com.macksie.app.auth

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.runBlocking
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The activation / sign-in flow at the level the unit harness
 * supports (Lane D, 2026-12-02): the password policy every road
 * shares, the session expiry boundaries the refresh machine reads,
 * and the fake repository's guard order — a short code, an expired
 * ticket, a policy-failing password, and a malformed backup email
 * are each refused before any device key or session exists. The
 * fake's accepted paths mint tokens through android.util.Base64,
 * which the JVM harness cannot run; those stay pinned by the Core's
 * own activation suite server-side.
 */
class AuthFlowTest {

    // ---- PasswordPolicy: one rule on every road ----

    @Test
    fun passwordPolicyLengthBoundsAreInclusive() {
        assertEquals("At least 12 characters.", PasswordPolicy.check("a".repeat(11), "knight"))
        assertNull(PasswordPolicy.check("a".repeat(12), "knight"))
        assertNull(PasswordPolicy.check("b".repeat(128), "knight"))
        assertEquals("At most 128 characters.", PasswordPolicy.check("b".repeat(129), "knight"))
    }

    @Test
    fun passwordPolicyBlocklistIsCaseInsensitive() {
        assertEquals(
            "That word is too well known. Choose another.",
            PasswordPolicy.check("QwErTyUiOp12", "knight"),
        )
        assertEquals(
            "That word is too well known. Choose another.",
            PasswordPolicy.check("LETMEIN12345", "knight"),
        )
    }

    @Test
    fun passwordPolicyRefusesTheAccountNameInAnyCase() {
        assertEquals(
            "Not your own name. Choose another.",
            PasswordPolicy.check("KnightRider1", "knightrider1"),
        )
        assertNull(PasswordPolicy.check("knightrider1-plus-a-tail", "knightrider1"))
    }

    @Test
    fun passwordPolicyAcceptsAnOrdinaryPassphrase() {
        assertNull(PasswordPolicy.check("a long and winding passphrase", "knight"))
    }

    // ---- Session expiry: the boundary is the expiry instant ----

    private fun session(accessExpiry: Long, refreshExpiry: Long) = Session(
        accountName = "lab-knight",
        tokens = SessionTokens(
            accessToken = "access",
            refreshToken = "refresh",
            familyId = "family",
            accessExpiresAtMillis = accessExpiry,
            refreshExpiresAtMillis = refreshExpiry,
        ),
    )

    @Test
    fun sessionExpiryBoundariesAreExact() {
        val s = session(accessExpiry = 1_000L, refreshExpiry = 5_000L)
        assertFalse(s.accessExpired(999L))
        assertTrue(s.accessExpired(1_000L))
        assertFalse(s.refreshExpired(4_999L))
        assertTrue(s.refreshExpired(5_000L))
    }

    @Test
    fun sessionLifetimesMatchTheBrief() {
        assertEquals(15 * 60 * 1000L, SessionLifetimes.ACCESS_MILLIS)
        assertEquals(30L * 24 * 60 * 60 * 1000L, SessionLifetimes.REFRESH_MILLIS)
    }

    // ---- FakeAuthRepository: the flow's guard order ----

    private class RecordingSessionManager : SessionManager {
        private val _session = MutableStateFlow<Session?>(null)
        override val session: StateFlow<Session?> = _session.asStateFlow()
        var established: Session? = null
        override fun establish(session: Session) {
            established = session
            _session.value = session
        }
        override suspend fun current(nowMillis: Long): Session? = _session.value
        override fun logout() {
            _session.value = null
        }
    }

    @Test
    fun fakeActivationRefusesABlankNameAndAShortCode() = runBlocking {
        val manager = RecordingSessionManager()
        val repo = FakeAuthRepository(manager)
        val blank = repo.activate("   ", "a-long-enough-code")
        assertTrue(blank is AuthRepository.ActivateResult.Rejected)
        assertEquals("A name is required.", (blank as AuthRepository.ActivateResult.Rejected).message)
        val short = repo.activate("lab-knight", "short")
        assertTrue(short is AuthRepository.ActivateResult.Rejected)
        assertEquals("Not that word.", (short as AuthRepository.ActivateResult.Rejected).message)
        assertNull(manager.established)
    }

    @Test
    fun fakeCompletionRefusesAnExpiredTicketBeforeAnythingElse() = runBlocking {
        val manager = RecordingSessionManager()
        val repo = FakeAuthRepository(manager)
        val expired = ActivationTicket(
            accountName = "lab-knight",
            ticketId = "ticket-1",
            expiresAtMillis = 1L,
        )
        // Even a policy-failing password and a bad email ride along:
        // expiry is checked first, and nothing is established.
        val result = repo.completeActivation(expired, "short", "not-an-email")
        assertTrue(result is AuthRepository.CompleteResult.Rejected)
        assertEquals(
            "That word has expired. Ask for another.",
            (result as AuthRepository.CompleteResult.Rejected).message,
        )
        assertNull(manager.established)
    }

    @Test
    fun fakeCompletionChecksPasswordPolicyThenEmailShape() = runBlocking {
        val manager = RecordingSessionManager()
        val repo = FakeAuthRepository(manager)
        val live = ActivationTicket(
            accountName = "lab-knight",
            ticketId = "ticket-2",
            expiresAtMillis = Long.MAX_VALUE,
        )
        val badPassword = repo.completeActivation(live, "short", "lab@example.com")
        assertTrue(badPassword is AuthRepository.CompleteResult.Rejected)
        assertEquals(
            "At least 12 characters.",
            (badPassword as AuthRepository.CompleteResult.Rejected).message,
        )
        val badEmail = repo.completeActivation(live, "a long and winding passphrase", "not-an-email")
        assertTrue(badEmail is AuthRepository.CompleteResult.Rejected)
        assertEquals(
            "That email address does not read true.",
            (badEmail as AuthRepository.CompleteResult.Rejected).message,
        )
        assertNull(manager.established)
    }

    @Test
    fun fakeLoginRefusesBlankCredentials() = runBlocking {
        val manager = RecordingSessionManager()
        val repo = FakeAuthRepository(manager)
        val noName = repo.login("  ", "a long and winding passphrase")
        assertTrue(noName is AuthRepository.CompleteResult.Rejected)
        val noPassword = repo.login("lab-knight", "")
        assertTrue(noPassword is AuthRepository.CompleteResult.Rejected)
        assertEquals(
            "Name and password are both required.",
            (noPassword as AuthRepository.CompleteResult.Rejected).message,
        )
        assertNull(manager.established)
    }
}
