package com.macksie.app.auth

import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow

/**
 * Owns the live session: access token in memory, refresh token in the
 * [TokenStore], rotation + reuse detection per brief §4.4.
 *
 * The real implementation will call the server's refresh endpoint (which
 * does the authoritative burn-and-issue). This skeleton performs the same
 * state machine locally so the UI and repositories can be built against the
 * true shape; [RefreshTransport] is the seam the server call plugs into.
 */
interface SessionManager {
    val session: StateFlow<Session?>

    /** Starts a fresh token family (activation / login). */
    fun establish(session: Session)

    /**
     * Returns a session with a live access token, refreshing (and rotating)
     * if needed. Null means: no session, or the family is dead and the user
     * must log in again.
     */
    suspend fun current(nowMillis: Long = System.currentTimeMillis()): Session?

    /** Revokes this device's family and forgets everything. */
    fun logout()
}

/** The server round-trip, isolated so the fake and the real one swap cleanly. */
interface RefreshTransport {
    /**
     * Presents [refreshToken] to the server. The server burns it and returns
     * a successor, or throws [RefreshRejected] (unknown / burned / expired).
     */
    suspend fun exchangeRefresh(refreshToken: String): SessionTokens

    suspend fun revokeFamily(familyId: String)
}

class RefreshRejected(message: String) : Exception(message)

class SessionManagerImpl(
    private val tokenStore: TokenStore,
    /** Null in the skeleton: refresh is simulated locally until the server lands. */
    private val transport: RefreshTransport? = null,
) : SessionManager {

    private val _session = MutableStateFlow<Session?>(null)
    override val session: StateFlow<Session?> = _session.asStateFlow()

    /** The last refresh token this device burned; presenting it again = theft. */
    private var lastBurnedRefresh: String? = null

    override fun establish(session: Session) {
        lastBurnedRefresh = null
        tokenStore.save(session)
        _session.value = session
    }

    override suspend fun current(nowMillis: Long): Session? {
        val live = _session.value
        if (live != null && !live.accessExpired(nowMillis)) return live

        val stored = tokenStore.load() ?: run {
            _session.value = null
            return null
        }
        if (nowMillis >= stored.refreshExpiresAtMillis) {
            tokenStore.clear()
            _session.value = null
            return null
        }

        // Reuse detection: a burned token presented again kills the family.
        if (stored.refreshToken == lastBurnedRefresh) {
            transport?.revokeFamily(stored.familyId)
            tokenStore.clear()
            _session.value = null
            return null
        }

        val next = try {
            transport?.exchangeRefresh(stored.refreshToken) ?: simulateExchange(stored, nowMillis)
        } catch (e: RefreshRejected) {
            tokenStore.clear()
            _session.value = null
            return null
        }

        lastBurnedRefresh = stored.refreshToken
        val session = Session(stored.accountName, next)
        tokenStore.save(session)
        _session.value = session
        return session
    }

    override fun logout() {
        _session.value = null
        lastBurnedRefresh = null
        tokenStore.clear()
    }

    /** Local stand-in for the server exchange: rotates both tokens, keeps the family. */
    private fun simulateExchange(stored: TokenStore.StoredRefresh, nowMillis: Long): SessionTokens =
        SessionTokens(
            accessToken = FakeSecrets.token(),
            refreshToken = FakeSecrets.token(),
            familyId = stored.familyId,
            accessExpiresAtMillis = nowMillis + SessionLifetimes.ACCESS_MILLIS,
            refreshExpiresAtMillis = stored.refreshExpiresAtMillis,
        )
}
