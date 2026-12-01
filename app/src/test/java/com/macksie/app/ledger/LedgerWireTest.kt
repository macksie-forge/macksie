package com.macksie.app.ledger

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Ledger wire, held to the W3 Core contract's exact
 * shapes (coordinator-proven 17/17 against the live Core):
 * the invoice, the face with its four lists and their
 * piles and the shop beside them, the create and paid
 * bodies, and the family refusal sentence carried whole.
 * No money moves on this wire, and no Standing number
 * stands on the face — a standing-shaped field in an
 * answer is ignored whole, pinned below.
 */
class LedgerWireTest {

    private val invoiceJson = """
        {"id":"i-1","house":null,"issuer":"knight","payer":"dame",
         "memo":"Two shirts, printed and folded","amount":"forty dollars",
         "post_id":"w-1","state":"unpaid","paid_by":null,"paid_at":null,
         "receipt_ref":null,"was_paid_at":null,"created_at":1796000000}
    """.trimIndent()

    private val paidJson = """
        {"id":"i-2","house":"h-1","issuer":"knight","payer":"dame",
         "memo":"A stall at the fair","amount":"ten dollars","post_id":null,
         "state":"paid","paid_by":"dame","paid_at":1796100000,
         "receipt_ref":"Cash at the fair","was_paid_at":null,
         "created_at":1796000000}
    """.trimIndent()

    @Test
    fun invoiceParsesTheContractShape() {
        val invoice = LedgerWire.parseInvoice(JSONObject(invoiceJson))
        assertEquals("i-1", invoice.id)
        assertNull(invoice.house)
        assertEquals("knight", invoice.issuer)
        assertEquals("dame", invoice.payer)
        assertEquals("Two shirts, printed and folded", invoice.memo)
        assertEquals("forty dollars", invoice.amount)
        assertEquals("w-1", invoice.postId)
        assertEquals("unpaid", invoice.state)
        assertFalse(invoice.paid)
        assertNull(invoice.paidBy)
        assertNull(invoice.paidAt)
        assertNull(invoice.receiptRef)
        assertNull(invoice.wasPaidAt)
        assertEquals(1796000000L, invoice.createdAt)
    }

    @Test
    fun paidInvoiceCarriesTheMarkAndTheHouse() {
        val invoice = LedgerWire.parseInvoice(JSONObject(paidJson))
        assertTrue(invoice.paid)
        assertEquals("h-1", invoice.house)
        assertEquals("dame", invoice.paidBy)
        assertEquals(1796100000L, invoice.paidAt)
        assertEquals("Cash at the fair", invoice.receiptRef)
        assertNull(invoice.postId)
    }

    @Test
    fun invoiceAnswerReadsTheInvoiceAloneOrNested() {
        val alone = LedgerWire.parseInvoiceAnswer(JSONObject(invoiceJson))
        assertEquals("i-1", alone.id)
        val nested = LedgerWire.parseInvoiceAnswer(JSONObject("""{"invoice":$paidJson}"""))
        assertEquals("i-2", nested.id)
        assertTrue(nested.paid)
    }

    @Test
    fun faceParsesListsPilesAndTheShop() {
        val face = LedgerWire.parseFace(
            JSONObject(
                """
                {"house":null,
                 "issued_unpaid":[$invoiceJson],"issued_paid":[$paidJson],
                 "owed_unpaid":[],"owed_paid":[$paidJson],
                 "piles":{"issued_unpaid":1,"issued_paid":1,"owed_unpaid":0,"owed_paid":1},
                 "shop":{"listings":3,"orders":[
                   {"id":"o-1","shop":"knight","listing_id":"l-1","title":"A shirt",
                    "price_cents":2500,"buyer":"dame","words":"","state":"placed",
                    "at":1796000000,"printful":"Print the blue one"}
                 ]}}
                """.trimIndent(),
            ),
        )
        assertNull(face.house)
        assertEquals(1, face.issuedUnpaid.size)
        assertEquals("i-1", face.issuedUnpaid[0].id)
        assertEquals(1, face.issuedPaid.size)
        assertEquals(0, face.owedUnpaid.size)
        assertEquals(1, face.owedPaid.size)
        assertEquals(1, face.pile("issued_unpaid"))
        assertEquals(1, face.pile("issued_paid"))
        assertEquals(0, face.pile("owed_unpaid"))
        assertEquals(1, face.pile("owed_paid"))
        assertEquals(3, face.shop.listings)
        assertEquals(1, face.shop.orders.size)
        assertEquals("A shirt", face.shop.orders[0].title)
        assertEquals("dame", face.shop.orders[0].buyer)
        assertEquals("Print the blue one", face.shop.orders[0].printful)
    }

    @Test
    fun houseFaceNamesItsHouseAndPilesFallBackToTheLists() {
        val face = LedgerWire.parseFace(
            JSONObject(
                """
                {"house":"h-1","issued_unpaid":[$paidJson],"issued_paid":[],
                 "owed_unpaid":[],"owed_paid":[]}
                """.trimIndent(),
            ),
        )
        assertEquals("h-1", face.house)
        assertEquals(1, face.pile("issued_unpaid"))
        assertEquals(0, face.pile("owed_paid"))
        assertEquals(0, face.shop.listings)
        assertTrue(face.shop.orders.isEmpty())
    }

    @Test
    fun createBodyLeavesEmptyWordsOutWhole() {
        val plain = LedgerWire.buildCreateBody("dame", "Two shirts", "", null, null)
        assertEquals("dame", plain.getString("payer"))
        assertEquals("Two shirts", plain.getString("memo"))
        assertFalse(plain.has("amount"))
        assertFalse(plain.has("house"))
        assertFalse(plain.has("post_id"))
        val full = LedgerWire.buildCreateBody("dame", "Two shirts", "forty dollars", "h-1", "w-1")
        assertEquals("forty dollars", full.getString("amount"))
        assertEquals("h-1", full.getString("house"))
        assertEquals("w-1", full.getString("post_id"))
    }

    @Test
    fun paidBodyCarriesTheReceiptNoteOnlyWhenWritten() {
        val bare = LedgerWire.buildPaidBody("")
        assertEquals(0, bare.length())
        val noted = LedgerWire.buildPaidBody("Cash at the fair")
        assertEquals("Cash at the fair", noted.getString("receipt_ref"))
        assertEquals(1, noted.length())
    }

    @Test
    fun theFaceIgnoresStandingShapedFieldsWhole() {
        // Standing is Benevolence's, and no Standing number
        // stands on the Ledger's face: an answer carrying
        // one parses to the same face, the field unread.
        val face = LedgerWire.parseFace(
            JSONObject(
                """
                {"house":null,"standing":42,"issued_unpaid":[],"issued_paid":[],
                 "owed_unpaid":[],"owed_paid":[],
                 "piles":{"issued_unpaid":0,"issued_paid":0,"owed_unpaid":0,"owed_paid":0},
                 "shop":{"listings":0,"orders":[]}}
                """.trimIndent(),
            ),
        )
        assertEquals(0, face.pile("issued_unpaid"))
        assertEquals(0, face.shop.listings)
    }

    @Test
    fun pileNamesAndTheNoMoneyWordsArePlain() {
        assertEquals(
            listOf(
                "Money owed to me, not yet paid",
                "Money owed to me, paid",
                "Money I owe, not yet paid",
                "Money I owe, paid",
            ),
            LedgerWords.PILES.map { it.second },
        )
        assertEquals(
            listOf("issued_unpaid", "issued_paid", "owed_unpaid", "owed_paid"),
            LedgerWords.PILES.map { it.first },
        )
        assertTrue(LedgerWords.NO_MONEY_MOVES.startsWith("No money moves in this app."))
        assertTrue(LedgerWords.NO_MONEY_MOVES.contains("says the money went"))
    }

    @Test
    fun invoiceStandingWordsArePlain() {
        val unpaid = LedgerWire.parseInvoice(JSONObject(invoiceJson))
        assertEquals("Not yet paid.", LedgerWords.stateWords(unpaid))
        val paid = LedgerWire.parseInvoice(JSONObject(paidJson))
        assertEquals("Paid.", LedgerWords.stateWords(paid))
        assertTrue(LedgerWords.paidWords(paid).startsWith("dame said the money went"))
        val unPaidAgain = LedgerWire.parseInvoice(
            JSONObject(
                """
                {"id":"i-3","house":null,"issuer":"knight","payer":"dame",
                 "memo":"A stall at the fair","amount":"ten dollars","post_id":null,
                 "state":"unpaid","paid_by":null,"paid_at":null,"receipt_ref":null,
                 "was_paid_at":1796100000,"created_at":1796000000}
                """.trimIndent(),
            ),
        )
        assertEquals(1796100000L, unPaidAgain.wasPaidAt)
        assertTrue(
            LedgerWords.wasPaidWords(unPaidAgain).contains("marked unpaid again"),
        )
    }

    @Test
    fun familySentenceIsTheCoresOwnWords() {
        assertEquals(
            "A family member cannot use the Ledger. The family version has no Ledger.",
            LedgerWords.FAMILY_SENTENCE,
        )
    }
}
