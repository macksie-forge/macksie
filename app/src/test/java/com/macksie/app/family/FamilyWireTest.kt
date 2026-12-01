package com.macksie.app.family

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The family wire contract (completion item (g) + KIDS-MODE.md),
 * in the Core's shipped shapes: FamilyChildView names the child
 * `child` and carries graduation as `graduation_pending_by`;
 * FamilyView carries the member's own link as `own_link`.
 * Servers win any divergence.
 */
class FamilyWireTest {

    @Test
    fun childrenParseWithEveryLinkedParent() {
        val view = FamilyWire.parseFamily(
            JSONObject(
                """{"children":[
                   {"child":"scarlett","birth_year":2017,"shop_parent":"knight",
                    "linked_parents":["knight","dame"],"graduation_pending_by":null},
                   {"child":"rowan","birth_year":2019,"shop_parent":"knight",
                    "linked_parents":["knight"],"graduation_pending_by":"knight"}],
                   "own_link":null}""",
            ),
        )
        assertEquals(2, view.children.size)
        assertEquals("scarlett", view.children[0].name)
        assertEquals(listOf("knight", "dame"), view.children[0].linkedParents)
        assertEquals(2017, view.children[0].birthYear)
        assertEquals("knight", view.children[0].shopParent)
        assertFalse(view.children[0].graduationStanding)
        assertTrue(view.children[1].graduationStanding)
        assertFalse(view.myGraduationStanding)
    }

    @Test
    fun myGraduationStandingReadsFromMyOwnLink() {
        val view = FamilyWire.parseFamily(
            JSONObject(
                """{"children":[],
                   "own_link":{"linked_parents":[{"parent":"knight","attested_at":100}],
                    "birth_year":2017,"shop_parent":"knight","created_at":100,
                    "graduation_pending_by":"knight"}}""",
            ),
        )
        assertTrue(view.myGraduationStanding)
        assertTrue(view.children.isEmpty())
    }

    @Test
    fun myLinkWithoutAGraduationStandsQuiet() {
        val view = FamilyWire.parseFamily(
            JSONObject(
                """{"children":[],
                   "own_link":{"linked_parents":[{"parent":"knight","attested_at":100}],
                    "birth_year":2017,"shop_parent":"knight","created_at":100,
                    "graduation_pending_by":null}}""",
            ),
        )
        assertFalse(view.myGraduationStanding)
    }

    @Test
    fun parsersShrugAtMissingFields() {
        val view = FamilyWire.parseFamily(JSONObject("{}"))
        assertTrue(view.children.isEmpty())
        assertFalse(view.myGraduationStanding)
        val child = FamilyWire.parseChild(JSONObject("""{"child":"solo"}"""))
        assertNull(child.birthYear)
        assertTrue(child.linkedParents.isEmpty())
    }
}
