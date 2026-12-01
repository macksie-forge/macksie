package com.macksie.app.launcher

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** The pin law mirrors the Core's set_pins validation — these
 *  cases are the Core's own refusal cases, so the two cannot
 *  quietly drift apart. */
class PinSpacesTest {

    @Test
    fun offeredSpacesAreTheWingsOnly() {
        assertEquals(31, PinSpaces.OFFERED.size)
        assertTrue(PinSpaces.canPin(1))
        assertTrue(PinSpaces.canPin(32))
        assertFalse(PinSpaces.canPin(22)) // Dù's post
        assertFalse(PinSpaces.canPin(33)) // the centre
        assertFalse(PinSpaces.canPin(0))
        assertFalse(PinSpaces.canPin(34))
    }

    @Test
    fun packageNamesReadAsTheCoreReadsThem() {
        assertTrue(PinSpaces.isPackageNameLike("com.example.maps"))
        assertTrue(PinSpaces.isPackageNameLike("org.example.messages"))
        assertFalse(PinSpaces.isPackageNameLike("not a package"))
        assertFalse(PinSpaces.isPackageNameLike(""))
        assertFalse(PinSpaces.isPackageNameLike(".leading.dot"))
        assertFalse(PinSpaces.isPackageNameLike("trailing.dot."))
        assertFalse(PinSpaces.isPackageNameLike("com.example.maps!"))
    }
}
