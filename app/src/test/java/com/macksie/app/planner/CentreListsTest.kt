package com.macksie.app.planner

import com.macksie.app.familymode.FamilyMode
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The centre placement of MY LISTS (item (i)): the face stands
 * at the centre (space 33) beside MY DEVICES / MY FAMILY in
 * both modes. The grown-up centre is unchanged otherwise —
 * exactly those three buttons, in that order. The kid centre
 * gains MY LISTS and nothing else from this item; space 33
 * already stands TRANSFORMED in the family map.
 */
class CentreListsTest {

    @Test fun grownUpCentreButtonsAreUnchangedPlusLists() {
        // Run 7 adds the NOTIFICATIONS door beside MY LISTS; the
        // three standing buttons keep their order ahead of it.
        // Run 9 (Lane A wave 2) adds the MY CONTACTS door beside
        // MY LISTS — the member's own private address book.
        assertEquals(
            listOf("MY DEVICES", "MY FAMILY", "MY LISTS", "MY CONTACTS", "NOTIFICATIONS"),
            CentreLists.GROWN_UP_BUTTONS,
        )
    }

    @Test fun kidCentreIncludesLists() {
        assertTrue("MY LISTS" in CentreLists.KID_BUTTONS)
        assertTrue("NOTIFICATIONS" in CentreLists.KID_BUTTONS)
        assertEquals(FamilyMode.State.TRANSFORMED, FamilyMode.state(33))
        assertFalse(33 in FamilyMode.ABSENT)
    }
}
