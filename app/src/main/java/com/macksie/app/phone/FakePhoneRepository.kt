package com.macksie.app.phone

/** The sandbox phone road: a small honest state machine the
 *  tests walk — no provider stands behind it, so its state
 *  says phone numbers are not switched on yet, and its actions
 *  refuse in plain words rather than pretending. */
class FakePhoneRepository(
    private var state: PhoneState = PhoneState(state = "none", last4 = null, providerLive = false),
) : PhoneRepository {

    val calls = mutableListOf<String>()

    override suspend fun phoneState(): PhoneState {
        calls.add("state")
        return state
    }

    override suspend fun addPhone(number: String): PhoneResult {
        calls.add("add:$number")
        if (!state.providerLive) {
            return PhoneResult.Refused("Phone numbers are not switched on yet.")
        }
        val digits = number.filter { it.isDigit() }
        state = PhoneState("pending", digits.takeLast(4), providerLive = true)
        return PhoneResult.Done(state)
    }

    override suspend fun verifyPhone(code: String): PhoneResult {
        calls.add("verify:$code")
        if (!state.providerLive) {
            return PhoneResult.Refused("Phone numbers are not switched on yet.")
        }
        if (code != "123456") return PhoneResult.Refused("That code did not match. Check it and try again.")
        state = state.copy(state = "verified")
        return PhoneResult.Done(state)
    }

    override suspend fun removePhone(): PhoneResult {
        calls.add("remove")
        state = PhoneState("none", null, state.providerLive)
        return PhoneResult.Done(state)
    }
}
