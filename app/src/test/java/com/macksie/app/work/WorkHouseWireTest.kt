package com.macksie.app.work

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The Work Board's house wiring, held to the W3 Core
 * contract's exact shapes (coordinator-proven 17/17
 * against the live Core): a post and its Work Record carry
 * the house as {id, name} when they stand under one, the
 * create body carries the house only when one is chosen,
 * and the house's records answer stands beside its id.
 */
class WorkHouseWireTest {

    private val housedPostJson = """
        {"id":"w-9","author":"knight","kind":"need","title":"Print the fair shirts",
         "body":"Fifty shirts for Saturday.","price":"eighty dollars",
         "where":"The fairground","when_text":"Friday","state":"open",
         "taken_by":null,"close_pending_by":null,"created_at":1796000000,
         "closed_at":null,"house":{"id":"h-1","name":"Knight's Shirts"}}
    """.trimIndent()

    @Test
    fun housedPostCarriesTheHouseName() {
        val post = WorkWire.parsePost(JSONObject(housedPostJson))
        assertEquals("h-1", post.house?.id)
        assertEquals("Knight's Shirts", post.house?.name)
        assertEquals(
            "Under the name of Knight's Shirts.",
            WorkWords.houseWords(post.house),
        )
    }

    @Test
    fun unhousedPostAndRecordCarryNoHouse() {
        val post = WorkWire.parsePost(
            JSONObject(
                """
                {"id":"w-1","author":"knight","kind":"need","title":"Fix the gate",
                 "body":"","price":"","where":"","when_text":"","state":"open",
                 "house":null}
                """.trimIndent(),
            ),
        )
        assertNull(post.house)
        assertEquals("", WorkWords.houseWords(post.house))
        val record = WorkWire.parseRecord(
            JSONObject(
                """
                {"id":"r-1","post_id":"w-1","poster":"knight","worker":"dame",
                 "title":"Fix the gate","price":"","receipt_ref":null,
                 "closed_at":1796000000,"house":null}
                """.trimIndent(),
            ),
        )
        assertNull(record.house)
    }

    @Test
    fun housedRecordCarriesTheHouseName() {
        val record = WorkWire.parseRecord(
            JSONObject(
                """
                {"id":"r-9","post_id":"w-9","poster":"knight","worker":"dame",
                 "title":"Print the fair shirts","price":"eighty dollars",
                 "receipt_ref":"Cash at the fair","closed_at":1796200000,
                 "house":{"id":"h-1","name":"Knight's Shirts"}}
                """.trimIndent(),
            ),
        )
        assertEquals("h-1", record.house?.id)
        assertEquals("Knight's Shirts", record.house?.name)
    }

    @Test
    fun createBodyCarriesTheHouseOnlyWhenChosen() {
        val plain = WorkWire.buildCreateBody("need", "Fix the gate", "", "", "", "")
        assertFalse(plain.has("house"))
        val housed = WorkWire.buildCreateBody(
            "need", "Print the fair shirts", "", "", "", "", houseId = "h-1",
        )
        assertEquals("h-1", housed.getString("house"))
    }

    @Test
    fun houseRecordsAnswerStandsBesideItsHouse() {
        val (root, bare) = WorkWire.splitRoot(
            """
            {"house":"h-1","records":[
              {"id":"r-9","post_id":"w-9","poster":"knight","worker":"dame",
               "title":"Print the fair shirts","price":"eighty dollars",
               "receipt_ref":null,"closed_at":1796200000,
               "house":{"id":"h-1","name":"Knight's Shirts"}}
            ]}
            """.trimIndent(),
        )
        assertNull(bare)
        val records = WorkWire.parseRecordList(root, bare)
        assertEquals(1, records.size)
        assertEquals("Knight's Shirts", records[0].house?.name)
        assertTrue(records[0].title.contains("fair shirts"))
    }
}
