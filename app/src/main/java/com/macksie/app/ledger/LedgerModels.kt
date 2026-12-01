package com.macksie.app.ledger

import com.macksie.app.shop.ShopOrder
import com.macksie.app.shop.ShopWire
import org.json.JSONObject
import java.time.Instant
import java.time.ZoneId
import java.time.format.DateTimeFormatter
import java.util.Locale

/**
 * The Ledger's wire shapes (MEETINGS-AND-WORK.md §4.3,
 * slice W3), parsed null-tolerantly in the house style: a
 * missing field is an empty one, never a crash.
 *
 * The Ledger is the money face. An invoice is words: who
 * raised it, who owes it, what it is for, and the amount in
 * the issuer's own free words. NO MONEY MOVES HERE — the one
 * who owes marks the invoice paid and says the money went;
 * the one who raised it may mark it unpaid again, and the
 * disagreement stands in the open. The face answers in
 * piles: the counts are the lists' own lengths, the same
 * numbers for everyone who may see them.
 *
 * The kingdom's pot is not on this face, and no Standing
 * number stands here — Standing is Benevolence's, and this
 * package holds no number of it.
 */

/** One invoice. [house] is the id of the house it was
 *  raised under, or null when it was raised under the
 *  issuer's own name. [amount] is the issuer's own free
 *  words. [wasPaidAt] keeps the last paid time after an
 *  issuer marks the invoice unpaid again — the history is
 *  not wiped. */
data class Invoice(
    val id: String,
    val house: String?,
    val issuer: String,
    val payer: String,
    val memo: String,
    val amount: String,
    val postId: String?,
    /** unpaid | paid, in the Core's words. */
    val state: String,
    val paidBy: String?,
    val paidAt: Long?,
    val receiptRef: String?,
    val wasPaidAt: Long?,
    val createdAt: Long,
) {
    val paid: Boolean get() = state == "paid"
}

/** My shop's face, standing on the Ledger: how many
 *  listings stand on my shelf, and the orders addressed
 *  to my shop, newest first. */
data class LedgerShop(
    val listings: Int,
    val orders: List<ShopOrder>,
)

/** One money face: the invoices I raised and the invoices
 *  I owe, each split paid and unpaid — as lists, and as
 *  piles (the counts). [house] names the house whose face
 *  this is, or stands null on my own name's face. */
data class LedgerFace(
    val house: String?,
    val issuedUnpaid: List<Invoice>,
    val issuedPaid: List<Invoice>,
    val owedUnpaid: List<Invoice>,
    val owedPaid: List<Invoice>,
    val piles: Map<String, Int>,
    val shop: LedgerShop,
) {
    fun pile(key: String): Int = piles[key] ?: when (key) {
        "issued_unpaid" -> issuedUnpaid.size
        "issued_paid" -> issuedPaid.size
        "owed_unpaid" -> owedUnpaid.size
        "owed_paid" -> owedPaid.size
        else -> 0
    }
}

/** Plain words for the Ledger: the four piles named as a
 *  person names them, an invoice's standing, and the
 *  family sentence verbatim. Pure, so the suites can hold
 *  every sentence to the design. */
object LedgerWords {

    /** The Core's family sentence, verbatim. The Ledger is
     *  absent for family accounts; where /me does not name
     *  the standing, this sentence is the backstop and the
     *  screens show it whole. */
    const val FAMILY_SENTENCE =
        "A family member cannot use the Ledger. The family version has no Ledger."

    /** The four piles, in plain words, in the face's order:
     *  what is owed to me first, then what I owe. */
    val PILES: List<Pair<String, String>> = listOf(
        "issued_unpaid" to "Money owed to me, not yet paid",
        "issued_paid" to "Money owed to me, paid",
        "owed_unpaid" to "Money I owe, not yet paid",
        "owed_paid" to "Money I owe, paid",
    )

    /** The words over the whole face: what marking paid
     *  means, said before anyone presses it. */
    const val NO_MONEY_MOVES =
        "No money moves in this app. Marking an invoice paid says the money went — " +
            "it was paid in the world, not here."

    /** An invoice's standing, in plain words. */
    fun stateWords(invoice: Invoice): String =
        if (invoice.paid) "Paid." else "Not yet paid."

    /** The paid line, when it stands: who said the money
     *  went, and when. */
    fun paidWords(invoice: Invoice): String {
        val by = invoice.paidBy ?: invoice.payer
        val day = invoice.paidAt?.let { dateWords(it) }.orEmpty()
        return if (day.isNotBlank()) {
            "$by said the money went, on $day."
        } else {
            "$by said the money went."
        }
    }

    /** The unpaid-again line, when a paid time stands in
     *  the record: the disagreement, in the open. */
    fun wasPaidWords(invoice: Invoice): String {
        val day = invoice.wasPaidAt?.let { dateWords(it) }.orEmpty()
        return if (day.isNotBlank()) {
            "It was marked paid on $day, and then marked unpaid again."
        } else {
            "It was marked paid once, and then marked unpaid again."
        }
    }

    /** A day, in plain words: 29 November 2026. */
    fun dateWords(epochSeconds: Long): String {
        if (epochSeconds <= 0L) return ""
        return runCatching {
            DateTimeFormatter.ofPattern("d MMMM yyyy", Locale.ENGLISH)
                .withZone(ZoneId.systemDefault())
                .format(Instant.ofEpochSecond(epochSeconds))
        }.getOrDefault("")
    }
}

object LedgerWire {

    private fun str(json: JSONObject, vararg names: String): String {
        for (name in names) {
            if (!json.isNull(name)) {
                val value = json.optString(name)
                if (value.isNotBlank()) return value
            }
        }
        return ""
    }

    private fun optStr(json: JSONObject, vararg names: String): String? =
        str(json, *names).ifBlank { null }

    /** A moment as the Core speaks it: unix seconds, or
     *  millis when the number is plainly that big. */
    private fun at(json: JSONObject, vararg names: String): Long {
        for (name in names) {
            if (json.isNull(name)) continue
            val raw = json.opt(name) ?: continue
            when (raw) {
                is Number -> {
                    val value = raw.toLong()
                    return if (value > 10_000_000_000L) value / 1000 else value
                }
                is String -> raw.toLongOrNull()?.let { return it }
            }
        }
        return 0L
    }

    private fun optAt(json: JSONObject, vararg names: String): Long? =
        at(json, *names).takeIf { it > 0L }

    fun parseInvoice(json: JSONObject): Invoice = Invoice(
        id = str(json, "id"),
        house = optStr(json, "house"),
        issuer = str(json, "issuer"),
        payer = str(json, "payer"),
        memo = str(json, "memo"),
        amount = str(json, "amount"),
        postId = optStr(json, "post_id", "postId"),
        state = str(json, "state").ifBlank { "unpaid" },
        paidBy = optStr(json, "paid_by", "paidBy"),
        paidAt = optAt(json, "paid_at", "paidAt"),
        receiptRef = optStr(json, "receipt_ref", "receiptRef"),
        wasPaidAt = optAt(json, "was_paid_at", "wasPaidAt"),
        createdAt = at(json, "created_at", "createdAt"),
    )

    /** One invoice, alone or under `invoice` (the create,
     *  paid, and unpaid answers speak the invoice itself). */
    fun parseInvoiceAnswer(root: JSONObject): Invoice =
        parseInvoice(root.optJSONObject("invoice") ?: root)

    private fun invoicesIn(root: JSONObject, key: String): List<Invoice> {
        val array = root.optJSONArray(key) ?: return emptyList()
        return (0 until array.length()).mapNotNull { index ->
            array.optJSONObject(index)?.let { parseInvoice(it) }
        }
    }

    /** The face answer: the four lists, their piles, the
     *  house the face stands under (null on my own name),
     *  and my shop standing beside them. */
    fun parseFace(root: JSONObject): LedgerFace {
        val issuedUnpaid = invoicesIn(root, "issued_unpaid")
        val issuedPaid = invoicesIn(root, "issued_paid")
        val owedUnpaid = invoicesIn(root, "owed_unpaid")
        val owedPaid = invoicesIn(root, "owed_paid")
        val pilesJson = root.optJSONObject("piles")
        val piles = mutableMapOf<String, Int>()
        for (key in listOf("issued_unpaid", "issued_paid", "owed_unpaid", "owed_paid")) {
            piles[key] = when {
                pilesJson != null && !pilesJson.isNull(key) -> pilesJson.optInt(key)
                key == "issued_unpaid" -> issuedUnpaid.size
                key == "issued_paid" -> issuedPaid.size
                key == "owed_unpaid" -> owedUnpaid.size
                else -> owedPaid.size
            }
        }
        val shopJson = root.optJSONObject("shop")
        val orders = mutableListOf<ShopOrder>()
        val orderArray = shopJson?.optJSONArray("orders")
        if (orderArray != null) {
            for (i in 0 until orderArray.length()) {
                orderArray.optJSONObject(i)?.let { orders += ShopWire.parseOrder(it) }
            }
        }
        return LedgerFace(
            house = optStr(root, "house"),
            issuedUnpaid = issuedUnpaid,
            issuedPaid = issuedPaid,
            owedUnpaid = owedUnpaid,
            owedPaid = owedPaid,
            piles = piles,
            shop = LedgerShop(
                listings = shopJson?.optInt("listings") ?: 0,
                orders = orders,
            ),
        )
    }

    /** The create body. Empty words are left out whole: no
     *  house means my own name, no amount means the words
     *  of the memo carry it, and no post tie means the
     *  invoice stands on its own. */
    fun buildCreateBody(
        payer: String,
        memo: String,
        amount: String,
        house: String?,
        postId: String?,
    ): JSONObject {
        val json = JSONObject()
            .put("payer", payer)
            .put("memo", memo)
        if (amount.isNotBlank()) json.put("amount", amount)
        if (!house.isNullOrBlank()) json.put("house", house)
        if (!postId.isNullOrBlank()) json.put("post_id", postId)
        return json
    }

    /** The paid body: the receipt note rides only when the
     *  payer wrote one. An empty body is a true mark too —
     *  the Core reads a missing body the same way. */
    fun buildPaidBody(receiptRef: String): JSONObject {
        val json = JSONObject()
        if (receiptRef.isNotBlank()) json.put("receipt_ref", receiptRef)
        return json
    }
}
