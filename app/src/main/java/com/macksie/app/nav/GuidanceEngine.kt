package com.macksie.app.nav

/**
 * THE ROAD — guidance itself, with no Android in it.
 *
 * Everything the drive does with a fix lives here as a pure
 * machine: follow the line, count the strikes when the wheels
 * leave it, ask for a new road, speak the maneuvers as they
 * near, notice the doorstep, and — only at the driver's
 * switch — salt and trim the anonymous probes. The machine
 * returns EFFECTS (speak this, re-route from here, send these
 * probes, we have arrived); the host performs them. The same
 * engine is driven by the room when the glass is lit and by
 * the guidance service when the screen is dark — one machine,
 * two pairs of hands, identical counsel.
 *
 * A fix the machine has already seen (same or older clock) is
 * refused at the door: two listeners may feed it — the room's
 * and the service's — and a doubled fix must never count as
 * two strikes.
 */
sealed interface GuidanceEffect {
    data class Speak(val words: String) : GuidanceEffect
    data class Reroute(val from: GeoPoint) : GuidanceEffect
    data class ProbesReady(val batch: List<Probe>) : GuidanceEffect
    object Arrived : GuidanceEffect
}

/** What the glass and the notification show of the drive. */
data class GuidanceSnapshot(
    val destName: String,
    val alongM: Double,
    val remainingM: Double,
    val nextStepWords: String?,
    val nextStepName: String?,
    val toNextStepM: Double?,
    val rerouting: Boolean,
    val arrived: Boolean,
)

class GuidanceEngine(
    initialRoute: NavRoute,
    val dest: GeoPoint,
    val destName: String,
    private val salt: String,
    private val trafficOn: Boolean,
) {
    var route: NavRoute = initialRoute
        private set

    private var pointIndex = 0
    private var announcedStep = -1
    private var announcedNear = -1
    private var offRouteStrikes = 0
    private var rerouting = false
    private val probes = ArrayList<Probe>()
    private var lastProbeMillis = 0L
    private var lastFlushMillis = 0L
    private var previousFix: Fix? = null
    private var lastFixMillis = Long.MIN_VALUE

    var arrived = false
        private set

    private var alongM = 0.0

    fun begin(nowMillis: Long): List<GuidanceEffect> {
        lastFlushMillis = nowMillis
        return route.steps.firstOrNull()
            ?.let { listOf(GuidanceEffect.Speak(it.words)) }
            ?: emptyList()
    }

    fun snapshot(): GuidanceSnapshot {
        val stepIndex = nextStep(alongM)
        val step = route.steps.getOrNull(stepIndex)
        return GuidanceSnapshot(
            destName = destName,
            alongM = alongM,
            remainingM = (route.distanceM - alongM).coerceAtLeast(0.0),
            nextStepWords = step?.words,
            nextStepName = step?.name,
            toNextStepM = step?.let { (it.alongM - alongM).coerceAtLeast(0.0) },
            rerouting = rerouting,
            arrived = arrived,
        )
    }

    /** The next maneuver ahead of an along-distance. */
    fun nextStep(alongM: Double): Int {
        var index = 0
        while (index < route.steps.lastIndex && route.steps[index].alongM < alongM + 15) {
            index++
        }
        return index
    }

    fun onFix(current: Fix, nowMillis: Long): List<GuidanceEffect> {
        if (arrived) return emptyList()
        if (current.atMillis <= lastFixMillis) return emptyList()
        lastFixMillis = current.atMillis
        val effects = ArrayList<GuidanceEffect>()
        val driven = route
        val points = driven.points
        if (points.isEmpty()) return emptyList()

        // Where on the line are we? Walk a window around the
        // last known point — the road ahead, not behind.
        var nearest = pointIndex
        var nearestDistance = Double.MAX_VALUE
        val from = (pointIndex - 5).coerceAtLeast(0)
        val to = (pointIndex + 80).coerceAtMost(points.lastIndex)
        for (i in from..to) {
            val d = NavMath.haversineM(points[i], current.at)
            if (d < nearestDistance) {
                nearestDistance = d
                nearest = i
            }
        }
        pointIndex = nearest
        val along = driven.cumulativeM.getOrElse(nearest) { 0.0 }
        alongM = along

        // Off the line? Two strikes and the road is re-drawn
        // from where the wheels actually are — on this phone.
        var offLine = Double.MAX_VALUE
        for (i in from until minOf(to, points.lastIndex)) {
            val d = NavMath.pointToSegmentM(current.at, points[i], points[i + 1])
            if (d < offLine) offLine = d
        }
        if (offLine > 60) offRouteStrikes++ else offRouteStrikes = 0
        if (offRouteStrikes >= 2 && !rerouting) {
            rerouting = true
            effects += GuidanceEffect.Speak("Re-routing")
            effects += GuidanceEffect.Reroute(current.at)
        }

        // Arrival: the line's end, or the destination's doorstep.
        val remaining = driven.distanceM - along
        if (remaining <= 40 || NavMath.haversineM(current.at, dest) <= 35) {
            arrived = true
            effects += GuidanceEffect.Speak("You've arrived")
            drainProbes()?.let { effects += GuidanceEffect.ProbesReady(it) }
            effects += GuidanceEffect.Arrived
            previousFix = current
            return effects
        }

        // The next maneuver: announced once from afar, spoken
        // again as it becomes the step at hand.
        val stepIndex = nextStep(along)
        val step = driven.steps.getOrNull(stepIndex)
        if (step != null) {
            val toStep = step.alongM - along
            if (toStep <= 320 && announcedNear != stepIndex) {
                announcedNear = stepIndex
                effects += GuidanceEffect.Speak(
                    "In ${NavMath.formatDist(toStep)}, " +
                        step.words.replaceFirstChar { it.lowercase() },
                )
            }
            if (announcedStep != stepIndex && toStep <= 320) {
                announcedStep = stepIndex
            } else if (announcedStep != stepIndex && announcedStep >= 0) {
                announcedStep = stepIndex
                effects += GuidanceEffect.Speak(step.words)
            }
        }

        // Probes: the middle of the trip only, coarsely, and
        // only at the driver's switch.
        if (trafficOn && current.accuracyM <= 50) {
            val edge = driven.edgeAt(along)
            if (edge != null && NavMath.probeAllowed(along, driven.distanceM) &&
                nowMillis - lastProbeMillis >= 20_000
            ) {
                val speed = current.speedKmh ?: previousFix?.let { previous ->
                    val dt = (current.atMillis - previous.atMillis) / 1000.0
                    if (dt > 1) NavMath.haversineM(previous.at, current.at) / dt * 3.6 else null
                }
                if (speed != null) {
                    probes.add(
                        Probe(
                            edgeId = edge.edgeId,
                            speedKmh = NavMath.quantizeSpeedKmh(speed),
                            bucket = nowMillis / 1000 / NavMath.BUCKET_SECONDS,
                            salt = salt,
                        ),
                    )
                    lastProbeMillis = nowMillis
                    flushProbes(force = false, nowMillis)?.let {
                        effects += GuidanceEffect.ProbesReady(it)
                    }
                }
            }
        }
        previousFix = current
        return effects
    }

    /** A fresh road, drawn from where the wheels are: the
     *  counsel resets, and the new first step is spoken. */
    fun onRerouted(fresh: NavRoute): List<GuidanceEffect> {
        route = fresh
        pointIndex = 0
        offRouteStrikes = 0
        announcedStep = -1
        announcedNear = -1
        rerouting = false
        alongM = 0.0
        return fresh.steps.firstOrNull()
            ?.let { listOf(GuidanceEffect.Speak(it.words)) }
            ?: emptyList()
    }

    fun onRerouteFailed() {
        rerouting = false
    }

    /** The probe satchel, emptied when it is full enough or
     *  old enough — the flush rule the road has always kept. */
    fun flushProbes(force: Boolean, nowMillis: Long): List<Probe>? {
        if (probes.isEmpty()) return null
        if (!force && probes.size < 4 && nowMillis - lastFlushMillis < 60_000) return null
        lastFlushMillis = nowMillis
        return drainProbes()
    }

    private fun drainProbes(): List<Probe>? {
        if (probes.isEmpty()) return null
        val batch = ArrayList(probes)
        probes.clear()
        return batch
    }
}
