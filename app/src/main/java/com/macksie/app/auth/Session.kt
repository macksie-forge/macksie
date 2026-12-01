package com.macksie.app.auth

/**
 * Opaque server-side session tokens (brief §4.4). Not JWTs: at this scale a
 * server lookup per request is free and buys instant revocation.
 *
 * - Access token: 32-byte CSPRNG bearer, SHA-256 at rest server-side,
 *   15-minute life, held in memory only on device.
 * - Refresh token: 32-byte CSPRNG bearer, SHA-256 at rest server-side,
 *   30-day absolute / 7-day idle life, stored Keystore-wrapped on device.
 * - Rotation: every refresh burns the presented token and issues a
 *   successor in the same family. Presenting a burned token means probable
 *   theft: the whole family is revoked and the user must log in again.
 */
data class SessionTokens(
    val accessToken: String,
    val refreshToken: String,
    /** Token family id; rotation keeps the family, revocation kills it. */
    val familyId: String,
    val accessExpiresAtMillis: Long,
    val refreshExpiresAtMillis: Long,
)

data class Session(
    val accountName: String,
    val tokens: SessionTokens,
) {
    fun accessExpired(nowMillis: Long): Boolean = nowMillis >= tokens.accessExpiresAtMillis
    fun refreshExpired(nowMillis: Long): Boolean = nowMillis >= tokens.refreshExpiresAtMillis
}

object SessionLifetimes {
    const val ACCESS_MILLIS: Long = 15 * 60 * 1000L
    const val REFRESH_MILLIS: Long = 30L * 24 * 60 * 60 * 1000L
}
