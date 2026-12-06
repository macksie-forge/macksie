package com.macksie.app.bank

import org.json.JSONObject

/**
 * The Bank's Bitcoin address, as the home Core serves it
 * (run #14): the founder's public wallet address — the one
 * address every tip line in the free rooms points at — read
 * from the Core's bank road:
 *
 *   GET /api/v1/bank/info  →  { "address": string|null, "uri": string|null }
 *
 * [address] is the wallet address in words; [uri] is the
 * `bitcoin:` URI a wallet app opens. Both are null until the
 * founder sets his wallet up — the Bank face says exactly
 * that, in plain words, and invents nothing.
 */
data class BankAddress(
    val address: String?,
    val uri: String?,
) {
    val isSet: Boolean get() = !address.isNullOrBlank()

    companion object {
        /** The wire shape, parsed in one place so the HTTP
         *  road and the tests can never drift apart. */
        fun parse(json: JSONObject): BankAddress = BankAddress(
            address = if (json.isNull("address")) null
                else json.optString("address").takeIf { it.isNotBlank() },
            uri = if (json.isNull("uri")) null
                else json.optString("uri").takeIf { it.isNotBlank() },
        )
    }
}

/** The tip line every free-content face carries (run #14):
 *  module payloads name the same address as `tip_btc_address`. */
object TipLine {
    /** The line as it stands while no address is set: it
     *  points at the Bank, honestly. */
    const val UNSET_LINE = "Tips go to the founder's Bitcoin wallet — see the Bank."

    /** The line once the address stands: it names the address. */
    fun lineFor(tipBtcAddress: String?): String =
        if (tipBtcAddress.isNullOrBlank()) UNSET_LINE
        else "Tip the founder in Bitcoin: $tipBtcAddress"

    fun parseTipAddress(json: JSONObject): String? {
        // Lane B's shipped shape: a `tip` object carrying bitcoin_address.
        val tip = json.optJSONObject("tip")
        if (tip != null && !tip.isNull("bitcoin_address")) {
            tip.optString("bitcoin_address").takeIf { it.isNotBlank() }?.let { return it }
        }
        return if (json.isNull("tip_btc_address")) null
        else json.optString("tip_btc_address").takeIf { it.isNotBlank() }
    }
}

interface BankRepository {
    /** The founder's Bitcoin address from the home Core. */
    suspend fun bankAddress(): BankAddress
}
