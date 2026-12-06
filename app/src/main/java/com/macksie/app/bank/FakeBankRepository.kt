package com.macksie.app.bank

/** The sandbox Bank: no wallet address stands yet — the honest
 *  empty state, exactly as the Core answers before the founder
 *  sets his wallet up. */
class FakeBankRepository : BankRepository {
    override suspend fun bankAddress(): BankAddress = BankAddress(address = null, uri = null)
}
