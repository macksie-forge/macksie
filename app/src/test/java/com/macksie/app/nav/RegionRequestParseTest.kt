package com.macksie.app.nav

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The bench's wire shape, as the phone reads it.
 */
class RegionRequestParseTest {

    @Test
    fun asksParseWithTheirWords() {
        val root = JSONObject(
            """{"requests":[
                {"id":"a1","region":"Georgia","note":"spring","created_at":42,"status":"waiting"},
                {"id":"b2","region":"Alabama","note":"","created_at":43,"status":"built"},
                {"region":"NoId","status":"waiting"},
                {"id":"","region":"BlankId","status":"waiting"}
            ]}""",
        )
        val asks = RegionRequest.parseList(root)
        assertEquals(2, asks.size)
        assertEquals("Georgia", asks[0].region)
        assertEquals("spring", asks[0].note)
        assertEquals(42L, asks[0].createdAtSeconds)
        assertFalse(asks[0].built)
        assertTrue(asks[1].built)
    }

    @Test
    fun anEmptyBenchParsesEmpty() {
        assertTrue(RegionRequest.parseList(JSONObject("""{"requests":[]}""")).isEmpty())
        assertTrue(RegionRequest.parseList(JSONObject("""{}""")).isEmpty())
    }

    @Test
    fun aPlacedAskParsesFromTheBenchAnswer() {
        val placed = RegionRequest.fromJson(
            JSONObject("""{"id":"c3","region":"Georgia","note":"","created_at":7,"status":"waiting"}"""),
        )
        assertEquals("c3", placed?.id)
        assertEquals("waiting", placed?.status)
    }
}
