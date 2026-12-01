package com.macksie.app.ui.nav

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/**
 * The style's letters: with a glyphs URL the map names its
 * roads, places, and water from the OpenMapTiles name layers;
 * without one the style is the v1 shapes, untouched.
 */
class NavStyleLabelsTest {

    private val tiles = File("/tmp/tiles.mbtiles")
    private val glyphsUrl = "http://127.0.0.1:4711/glyphs/{fontstack}/{range}.pbf"

    private fun layers(style: JSONObject): Map<String, JSONObject> {
        val arr = style.getJSONArray("layers")
        return (0 until arr.length()).associate {
            val layer = arr.getJSONObject(it)
            layer.getString("id") to layer
        }
    }

    @Test
    fun withGlyphsTheMapHasLetters() {
        val style = JSONObject(NavStyle.styleJson(tiles, glyphsUrl))
        assertEquals(glyphsUrl, style.getString("glyphs"))
        val byId = layers(style)

        val road = byId.getValue("road-labels")
        assertEquals("symbol", road.getString("type"))
        assertEquals("transportation_name", road.getString("source-layer"))
        assertEquals("line", road.getJSONObject("layout").getString("symbol-placement"))
        assertEquals("{name}", road.getJSONObject("layout").getString("text-field"))
        assertEquals(
            NavStyle.FONT_STACK,
            road.getJSONObject("layout").getJSONArray("text-font").getString(0),
        )

        val major = byId.getValue("place-labels-major")
        assertEquals("place", major.getString("source-layer"))
        val minor = byId.getValue("place-labels-minor")
        assertEquals("place", minor.getString("source-layer"))
        val water = byId.getValue("water-labels")
        assertEquals("water_name", water.getString("source-layer"))

        // The v1 shapes stand underneath, unchanged.
        assertTrue(byId.containsKey("roads-motorway"))
        assertTrue(byId.containsKey("places"))
        // Letters draw over the shapes, under nothing else the
        // style itself owns.
        val ids = style.getJSONArray("layers").let { arr ->
            (0 until arr.length()).map { arr.getJSONObject(it).getString("id") }
        }
        assertTrue(ids.indexOf("road-labels") > ids.indexOf("roads-motorway"))
    }

    @Test
    fun withoutGlyphsTheStyleIsV1() {
        val style = JSONObject(NavStyle.styleJson(tiles))
        assertFalse(style.has("glyphs"))
        val byId = layers(style)
        assertFalse(byId.containsKey("road-labels"))
        assertFalse(byId.containsKey("place-labels-major"))
        assertFalse(byId.containsKey("water-labels"))
        assertTrue(byId.values.none { it.getString("type") == "symbol" })
    }
}
