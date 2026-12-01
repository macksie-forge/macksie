package com.macksie.app.nav

import com.graphhopper.GHRequest
import com.graphhopper.GraphHopper
import com.graphhopper.config.Profile
import com.graphhopper.json.Statement
import com.graphhopper.util.CustomModel
import com.graphhopper.util.Instruction
import com.graphhopper.util.RoundaboutInstruction
import java.io.File
import java.util.Locale

/**
 * The road's engine, on the phone: GraphHopper over the pack's
 * own graph. Routing never leaves the device — no signal, no
 * server, no account. The graph is the pack's; the profiles are
 * the build's (car first, then bike and foot, as the import
 * made them).
 *
 * Not thread-safe by design: the screen drives it from one
 * background lane at a time.
 */
class RoadRouter {

    private var hopper: GraphHopper? = null
    private var loadedPack: String? = null

    val isLoaded: Boolean get() = hopper != null

    /** Open a pack's graph (or keep the one already open). */
    fun load(packId: String, graphDir: File) {
        if (loadedPack == packId && hopper != null) return
        close()
        val created = GraphHopper()
        created.graphHopperLocation = graphDir.absolutePath
        // GraphHopper 8 retired "fastest" for the car: the
        // custom model below is its named successor (pure
        // time-by-speed, destination-only roads discouraged).
        // It is written identically in the node's graph-build
        // config, so the CH preparation baked into the pack and
        // the profile this phone asks with are the same road.
        fun fastestModel(): CustomModel {
            val model = CustomModel()
            model.distanceInfluence = 0.0
            model.addToPriority(
                Statement.If("road_access == DESTINATION", Statement.Op.MULTIPLY, "0.1"),
            )
            return model
        }
        created.setProfiles(
            Profile("car").setVehicle("car").setWeighting("custom").setCustomModel(fastestModel()),
            Profile("bike").setVehicle("bike").setWeighting("custom").setCustomModel(fastestModel()),
            Profile("foot").setVehicle("foot").setWeighting("custom").setCustomModel(fastestModel()),
        )
        created.importOrLoad()
        hopper = created
        loadedPack = packId
    }

    fun close() {
        runCatching { hopper?.close() }
        hopper = null
        loadedPack = null
    }

    /**
     * The road from here to there. Asks the graph for the
     * segment stretches alongside (edge ids, and its own times
     * and free speeds where it offers them) — traffic and the
     * probe law both speak in those stretches. If the graph
     * refuses the extra detail, the plain road still answers.
     */
    fun route(from: GeoPoint, to: GeoPoint, profile: String = "car"): NavRoute {
        val engine = hopper ?: throw IllegalStateException("No pack's graph is open.")
        val response = routeResponse(engine, from, to, profile, listOf("edge_id", "time", "max_speed"))
            ?: routeResponse(engine, from, to, profile, listOf("edge_id"))
            ?: throw IllegalStateException("The road found no way between those points.")
        if (response.hasErrors()) {
            throw IllegalStateException(
                response.errors.firstOrNull()?.message
                    ?: "The road found no way between those points.",
            )
        }
        val path = response.best
        // PointList's size hides behind a protected field, so
        // the line is walked by its iterator instead.
        val points = ArrayList<GeoPoint>()
        val cumulative = ArrayList<Double>()
        var along = 0.0
        var previous: GeoPoint? = null
        for (gp in path.points) {
            val point = GeoPoint(gp.lat, gp.lon)
            if (previous != null) along += NavMath.haversineM(previous, point)
            points.add(point)
            cumulative.add(along)
            previous = point
        }

        // Segment stretches: the edge under each span of points,
        // with the graph's time and free speed when it gave them.
        val details = path.pathDetails
        val edgeDetails = details["edge_id"] ?: emptyList()
        val timeDetails = details["time"]
        val speedDetails = details["max_speed"]
        fun detailAt(list: List<com.graphhopper.util.details.PathDetail>?, index: Int): Double? {
            val detail = list?.getOrNull(index) ?: return null
            return (detail.value as? Number)?.toDouble()
        }
        val edges = edgeDetails.mapIndexed { index, detail ->
            val first = detail.first.coerceIn(0, (cumulative.size - 1).coerceAtLeast(0))
            val last = detail.last.coerceIn(first, (cumulative.size - 1).coerceAtLeast(0))
            EdgeStretch(
                edgeId = (detail.value as? Number)?.toInt() ?: -1,
                fromM = cumulative.getOrElse(first) { 0.0 },
                toM = cumulative.getOrElse(last) { 0.0 },
                graphTimeS = detailAt(timeDetails, index)?.div(1000.0),
                freeSpeedKmh = detailAt(speedDetails, index),
            )
        }.filter { it.edgeId >= 0 }

        // The spoken steps. A step's along-distance is where its
        // maneuver point sits on the line — found by walking the
        // points to the instruction's own first point.
        val steps = ArrayList<NavStep>()
        val instructions = path.instructions
        for (i in instructions.indices) {
            val instruction = instructions[i]
            val at = instruction.points.let { pts ->
                val first = pts.iterator().takeIf { it.hasNext() }?.next()
                if (first != null) GeoPoint(first.lat, first.lon)
                else points.lastOrNull() ?: from
            }
            steps.add(
                NavStep(
                    words = stepWords(instruction, isFirst = i == 0),
                    name = instruction.name.orEmpty(),
                    distanceM = instruction.distance,
                    at = at,
                    alongM = nearestAlong(points, cumulative, at),
                ),
            )
        }
        return NavRoute(
            distanceM = path.distance,
            durationS = path.time / 1000.0,
            points = points,
            cumulativeM = cumulative,
            steps = steps,
            edges = edges,
        )
    }

    /** One asking of the graph: first as profiled (the pack's
     *  CH preparation answers if it matches), then with CH set
     *  aside — plain A* always can. A response carrying errors
     *  is returned only when nothing better answered, so the
     *  caller can speak the graph's own refusal. */
    private fun routeResponse(
        engine: GraphHopper,
        from: GeoPoint,
        to: GeoPoint,
        profile: String,
        pathDetails: List<String>,
    ): com.graphhopper.GHResponse? {
        val plain = runCatching { engine.route(request(from, to, profile, pathDetails)) }.getOrNull()
        if (plain != null && !plain.hasErrors()) return plain
        val noCh = runCatching {
            engine.route(request(from, to, profile, pathDetails).putHint("ch.disable", true))
        }.getOrNull()
        if (noCh != null && !noCh.hasErrors()) return noCh
        return plain
    }

    private fun request(
        from: GeoPoint,
        to: GeoPoint,
        profile: String,
        pathDetails: List<String>,
    ): GHRequest {
        val request = GHRequest(from.lat, from.lon, to.lat, to.lon)
        request.setProfile(profile)
        request.setLocale(Locale.US)
        request.setPathDetails(pathDetails)
        // The house style: instructions in full, geometry whole.
        request.putHint("instructions", true)
        return request
    }

    /** The along-route distance of the point nearest to `at`. */
    private fun nearestAlong(
        points: List<GeoPoint>,
        cumulative: List<Double>,
        at: GeoPoint,
    ): Double {
        var best = 0.0
        var bestDistance = Double.MAX_VALUE
        for (i in points.indices) {
            val d = NavMath.haversineM(points[i], at)
            if (d < bestDistance) {
                bestDistance = d
                best = cumulative[i]
            }
        }
        return best
    }

    companion object {
        /**
         * The plain words for one maneuver — what the screen
         * shows large and the voice speaks. Built from
         * GraphHopper's sign and the street's name; an unnamed
         * road is spoken of plainly, never invented. The first
         * step of a route is the heading-out.
         */
        fun stepWords(instruction: Instruction, isFirst: Boolean): String {
            val name = instruction.name.orEmpty()
            val onto = if (name.isEmpty()) "" else " onto $name"
            val on = if (name.isEmpty()) "" else " on $name"
            if (isFirst && instruction.sign != Instruction.FINISH) {
                return if (name.isEmpty()) "Head out" else "Head out$on"
            }
            return when (instruction.sign) {
                Instruction.FINISH -> "You've arrived"
                Instruction.U_TURN_LEFT, Instruction.U_TURN_RIGHT,
                Instruction.U_TURN_UNKNOWN -> "Make a U-turn$onto"
                Instruction.TURN_SHARP_LEFT -> "Turn sharp left$onto"
                Instruction.TURN_LEFT -> "Turn left$onto"
                Instruction.TURN_SLIGHT_LEFT -> "Bear left$onto"
                Instruction.TURN_SLIGHT_RIGHT -> "Bear right$onto"
                Instruction.TURN_RIGHT -> "Turn right$onto"
                Instruction.TURN_SHARP_RIGHT -> "Turn sharp right$onto"
                Instruction.KEEP_LEFT -> "Keep left at the fork$onto"
                Instruction.KEEP_RIGHT -> "Keep right at the fork$onto"
                Instruction.USE_ROUNDABOUT -> {
                    val exit = (instruction as? RoundaboutInstruction)?.exitNumber ?: 0
                    if (exit > 0) "At the roundabout, take exit $exit$onto"
                    else "Enter the roundabout$onto"
                }
                Instruction.LEAVE_ROUNDABOUT -> "Exit the roundabout$onto"
                Instruction.REACHED_VIA -> "Waypoint reached"
                Instruction.CONTINUE_ON_STREET ->
                    if (name.isEmpty()) "Continue straight" else "Continue$onto"
                else -> if (name.isEmpty()) "Continue straight" else "Continue$on"
            }
        }
    }
}
