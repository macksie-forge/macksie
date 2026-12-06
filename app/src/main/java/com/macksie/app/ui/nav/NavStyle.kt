package com.macksie.app.ui.nav

import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The road's night dress: a MapLibre style over the pack's own
 * vector tiles (the OpenMapTiles layers Planetiler lays down),
 * in the Midnight Garden's colours — midnight fields, blue-grey
 * water, roads in the wing tones by rank. The route and traffic layers are added
 * by the screen at runtime, over this.
 *
 * Letters: when a glyphs URL is given — the app's own loopback
 * letter server, serving the bundled Noto Sans ranges from the
 * APK — the style gains text layers: road names riding their
 * lines out of `transportation_name`, place names standing
 * over their seeds out of `place`, water named out of
 * `water_name`. Without one the style is the shapes alone,
 * exactly as v1 was; the road degrades, never dies.
 */
object NavStyle {

    // The theme's own colours, as hex the style understands.
    private const val FIELD = "#E8EBE6"      // paper field (map ground)
    private const val LAND = "#FAFAF7"       // paper land
    private const val WATER = "#DCE8E2"      // pale water
    private const val GOLD = "#FFFFFF"        // white (motorways, place seeds)
    private const val GOLD_DIM = "#0F6657"    // the one accent (routes)
    private const val ROAD_MAJOR = "#C6CFC8" // road line
    private const val ROAD_MID = "#C6CFC8"   // road line
    private const val ROAD_MINOR = "#9FB4A8" // faint road line
    private const val BUILDING = "#E3E7E1"   // building fill
    private const val STARLIGHT = "#1D2521"  // ink (labels)
    private const val WATER_LABEL = "#55605A" // muted (water labels)

    /** The font stack the letter layers ask for — the one the
     *  bundled glyphs carry (see nav/GlyphServer). */
    const val FONT_STACK = "Noto Sans Regular"

    const val SOURCE_ID = "pack"
    const val ROUTE_SOURCE = "route"
    const val ROUTE_LAYER = "route-line"
    const val ROUTE_CASING_LAYER = "route-casing"
    const val TRAFFIC_SOURCE = "traffic"
    const val TRAFFIC_LAYER = "traffic-line"
    const val MARKER_SOURCE = "markers"
    const val MARKER_LAYER = "marker-dots"

    fun styleJson(tiles: File, glyphsUrl: String? = null): String {
        val root = JSONObject()
        root.put("version", 8)
        root.put("name", "Macksie Day")
        val sources = JSONObject()
        sources.put(
            SOURCE_ID,
            JSONObject()
                .put("type", "vector")
                .put("url", "mbtiles://${tiles.absolutePath}"),
        )
        root.put("sources", sources)
        if (glyphsUrl != null) {
            root.put("glyphs", glyphsUrl)
        }

        val layers = JSONArray()
        layers.put(layer("background", "background", null, paint("background-color", FIELD)))

        layers.put(
            layer(
                "landcover", "fill", "landcover",
                paint("fill-color", LAND).put("fill-opacity", 0.7),
            ),
        )
        layers.put(
            layer(
                "water", "fill", "water",
                paint("fill-color", WATER),
            ),
        )
        layers.put(
            layer(
                "waterway", "line", "waterway",
                paint("line-color", WATER).put("line-width", 1.2),
            ),
        )
        layers.put(
            layer(
                "building", "fill", "building",
                paint("fill-color", BUILDING).put("fill-opacity", 0.55),
            ).put("minzoom", 13),
        )

        // Roads by rank: casing first (a breath of field under
        // each road), then the peach spine of the fast roads,
        // then the lesser roads in rose, iris and quiet grey.
        fun roadLayer(id: String, classes: List<String>, color: String, width: Double, casing: Boolean) {
            val filter = JSONArray()
                .put("in")
                .put("class")
                .also { arr -> classes.forEach { arr.put(it) } }
            val p = paint("line-color", color)
                .put("line-width", width)
                .put("line-cap", "round")
                .put("line-join", "round")
            if (casing) p.put("line-opacity", 0.9)
            layers.put(
                layer(id, "line", "transportation", p)
                    .put("filter", filter)
                    .put("minzoom", if (classes.contains("path")) 13 else 5),
            )
        }
        roadLayer("roads-casing", listOf("motorway", "trunk", "primary", "secondary", "tertiary", "minor", "service"), FIELD, 3.4, true)
        roadLayer("roads-motorway", listOf("motorway"), GOLD, 2.6, false)
        roadLayer("roads-major", listOf("trunk", "primary"), ROAD_MAJOR, 2.2, false)
        roadLayer("roads-mid", listOf("secondary", "tertiary"), ROAD_MID, 1.6, false)
        roadLayer("roads-minor", listOf("minor", "service"), ROAD_MINOR, 1.1, false)
        roadLayer("roads-path", listOf("path", "track"), ROAD_MINOR, 0.8, false)

        // Towns as peach seeds on the field.
        val placeFilter = JSONArray().put("in").put("class")
            .also { arr -> listOf("city", "town", "village").forEach { arr.put(it) } }
        layers.put(
            layer(
                "places", "circle", "place",
                paint("circle-color", GOLD)
                    .put("circle-radius", 3)
                    .put("circle-stroke-color", STARLIGHT)
                    .put("circle-stroke-width", 0.8),
            ).put("filter", placeFilter),
        )

        // The letters, when the house's glyphs are serving:
        // water under roads under places, the way a map's eye
        // travels. Runtime layers (route, traffic, markers)
        // are added over these by the screen, as before.
        if (glyphsUrl != null) {
            layers.put(
                symbolLayer(
                    "water-labels", "water_name", 10, 11.5, WATER_LABEL,
                    linePlacement = false,
                ),
            )
            layers.put(
                symbolLayer(
                    "road-labels", "transportation_name", 12, 11.5, STARLIGHT,
                    linePlacement = true,
                ).put("filter", JSONArray().put("!=").put("name").put("")),
            )
            layers.put(
                symbolLayer(
                    "place-labels-major", "place", 5, 15.0, STARLIGHT,
                    linePlacement = false,
                ).put(
                    "filter",
                    JSONArray().put("in").put("class").put("city").put("town"),
                ),
            )
            layers.put(
                symbolLayer(
                    "place-labels-minor", "place", 11, 11.5, STARLIGHT,
                    linePlacement = false,
                ).put(
                    "filter",
                    JSONArray().put("in").put("class")
                        .put("village").put("suburb").put("neighbourhood")
                        .put("hamlet").put("quarter"),
                ),
            )
        }

        root.put("layers", layers)
        return root.toString()
    }

    private fun symbolLayer(
        id: String,
        sourceLayer: String,
        minzoom: Int,
        textSize: Double,
        textColor: String,
        linePlacement: Boolean,
    ): JSONObject {
        val layout = JSONObject()
            .put("text-field", "{name}")
            .put("text-font", JSONArray().put(FONT_STACK))
            .put("text-size", textSize)
            .put("text-max-width", 8)
        if (linePlacement) {
            layout
                .put("symbol-placement", "line")
                .put("text-rotation-alignment", "map")
                .put("symbol-spacing", 250)
        }
        return JSONObject()
            .put("id", id)
            .put("type", "symbol")
            .put("source", SOURCE_ID)
            .put("source-layer", sourceLayer)
            .put("minzoom", minzoom)
            .put("layout", layout)
            .put(
                "paint",
                paint("text-color", textColor)
                    .put("text-halo-color", FIELD)
                    .put("text-halo-width", 1.5),
            )
    }

    private fun paint(key: String, value: Any): JSONObject = JSONObject().put(key, value)

    private fun layer(id: String, type: String, sourceLayer: String?, paint: JSONObject): JSONObject {
        val layer = JSONObject()
            .put("id", id)
            .put("type", type)
        if (sourceLayer != null) {
            layer.put("source", SOURCE_ID)
            layer.put("source-layer", sourceLayer)
        }
        layer.put("paint", paint)
        return layer
    }
}
