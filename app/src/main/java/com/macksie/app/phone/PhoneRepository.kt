package com.macksie.app.phone

import org.json.JSONObject

/**
 * The member's own phone number, as the home Core serves it
 * (run #14). The roads:
 *
 *   GET  /api/v1/accounts/phone          → own state
 *   POST /api/v1/accounts/phone          { number }  — start: a code is sent
 *   POST /api/v1/accounts/phone/confirm  { code }    — confirm the code
 *   POST /api/v1/accounts/phone/remove   {}          — take the number off
 *
 * The state answer:
 *   { "state": "none"|"pending"|"verified",
 *     "last4": string|null,
 *     "provider_on": boolean }
 *
 * [providerLive] is the road's own word on whether a live
 * phone provider stands behind it: while it is false the
 * Settings face says phone numbers are not switched on yet —
 * driven by this answer, never hardcoded. A refusal (a troll
 * account asking, say) arrives as the road's plain sentence
 * and is shown whole.
 */
data class PhoneState(
    val state: String,
    val last4: String?,
    val providerLive: Boolean,
) {
    val isVerified: Boolean get() = state == "verified"
    val isPending: Boolean get() = state == "pending"

    /** The state in plain words, for the Settings face. */
    fun plainWords(): String = when {
        !providerLive -> "Phone numbers are not switched on yet."
        isVerified -> "Your phone number is set and confirmed. It ends in ${last4 ?: "····"}."
        isPending -> "Your phone number is waiting for its code. It ends in ${last4 ?: "····"}."
        else -> "You have no phone number set."
    }

    companion object {
        fun parse(json: JSONObject): PhoneState = PhoneState(
            state = json.optString("state").ifBlank { "none" },
            last4 = if (json.isNull("last4")) null
                else json.optString("last4").takeIf { it.isNotBlank() },
            providerLive = json.optBoolean("provider_on", false),
        )
    }
}

/** One phone action's outcome: done, or refused in the road's
 *  own plain words. */
sealed interface PhoneResult {
    data class Done(val state: PhoneState) : PhoneResult
    data class Refused(val words: String) : PhoneResult
}

interface PhoneRepository {
    /** The member's own phone state. Throws with the road's
     *  plain sentence when the road refuses the read itself. */
    suspend fun phoneState(): PhoneState

    /** Add or change the number: starts the code check. */
    suspend fun addPhone(number: String): PhoneResult

    /** Confirm the code that arrived by text. */
    suspend fun verifyPhone(code: String): PhoneResult

    /** Take the number off the account. */
    suspend fun removePhone(): PhoneResult
}
