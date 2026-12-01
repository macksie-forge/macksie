package com.macksie.app.nav

import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test

/**
 * The letter server's door policy: only the bundled stack,
 * only the bundled ranges, no climbs, no strangers.
 */
class GlyphPathsTest {

    @Test
    fun bundledRangesParse() {
        for (range in GlyphPaths.RANGES) {
            val parsed = GlyphPaths.parse("/glyphs/Noto%20Sans%20Regular/$range.pbf")
            assertEquals(GlyphPaths.STACK to range, parsed)
        }
        // The stack also arrives unencoded from some clients.
        assertEquals(
            GlyphPaths.STACK to "0-255",
            GlyphPaths.parse("/glyphs/Noto Sans Regular/0-255.pbf"),
        )
    }

    @Test
    fun strangersAndClimbsAreRefused() {
        // A range the APK does not carry (Cyrillic) — honest 404.
        assertNull(GlyphPaths.parse("/glyphs/Noto%20Sans%20Regular/1024-1279.pbf"))
        // Another stack entirely.
        assertNull(GlyphPaths.parse("/glyphs/Noto%20Sans%20Bold/0-255.pbf"))
        // Climbs and wanderings.
        assertNull(GlyphPaths.parse("/glyphs/Noto%20Sans%20Regular/../0-255.pbf"))
        assertNull(GlyphPaths.parse("/glyphs/../secret"))
        assertNull(GlyphPaths.parse("/fonts/Noto%20Sans%20Regular/0-255.pbf"))
        assertNull(GlyphPaths.parse("/glyphs/Noto%20Sans%20Regular/0-255"))
        assertNull(GlyphPaths.parse("/glyphs/Noto%20Sans%20Regular/255-0.pbf"))
        assertNull(GlyphPaths.parse(""))
    }

    @Test
    fun assetPathsStayUnderTheGlyphsTree() {
        assertEquals(
            "glyphs/Noto Sans Regular/8192-8447.pbf",
            GlyphPaths.assetPath(GlyphPaths.STACK, "8192-8447"),
        )
    }
}
