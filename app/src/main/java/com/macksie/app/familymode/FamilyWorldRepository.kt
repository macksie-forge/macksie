package com.macksie.app.familymode

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

/**
 * The family version's roads, behind one interface: the standing,
 * the friend roads, the report roads, the dashboard, and the
 * pins. Every road rides the member's own session — the Core
 * resolves who is speaking from the token, and a refusal comes
 * back in the Core's own plain words, shown whole wherever the
 * member meets it.
 */
interface FamilyWorldRepository {

    /** The signed-in member's family standing (see [FamilyWorldWire.parseStanding]). */
    suspend fun standing(): FamilyStanding

    /** The kid's world: standing friends, pending, family circle. */
    suspend fun kidWorld(): KidWorld

    /** The parent's friend reading: the queue + each kid's friends. */
    suspend fun parentFriends(): ParentFriends

    /** A kid asks another kid to be friends. The Core's refusal
     *  sentence is the exception's message, shown whole. */
    suspend fun requestFriend(other: String): FriendConnection

    /** A linked parent says yes for their child's side. */
    suspend fun approveFriend(id: String): FriendConnection

    /** A linked parent ends a connection — at once, alone (§9.3's
     *  narrowing rule: safety never waits for agreement). */
    suspend fun endFriend(id: String): FriendConnection

    /** The kid's own report stones. */
    suspend fun myReports(): List<KidReport>

    /** The tap: a report, complete with or without a why. */
    suspend fun makeReport(subjectKind: String, subjectRef: String, why: String?): KidReport

    /** A parent's reports: made by their kids, and about them. */
    suspend fun parentReports(): ParentReports

    /** One child's dashboard, for their linked parents only. */
    suspend fun dashboard(child: String): Dashboard

    /** Set a child's Drawer pins (a parent's hand, space 30). */
    suspend fun setChildPins(child: String, pins: Map<Int, String>): Map<Int, String>
}

class HttpFamilyWorldRepository(
    private val sessionManager: SessionManager,
    private val baseUrl: String,
) : FamilyWorldRepository {

    class FamilyWorldFailure(message: String) : Exception(message)

    override suspend fun standing(): FamilyStanding {
        val me = runCatching { request("GET", "/api/v1/accounts/me", null) }.getOrNull()
        val family = runCatching { request("GET", "/api/v1/accounts/family", null) }.getOrNull()
        return FamilyWorldWire.parseStanding(me, family)
    }

    override suspend fun kidWorld(): KidWorld {
        val standing = standing()
        val root = request("GET", "/api/v1/family/friends", null)
        return FamilyWorldWire.parseKidFriends(root, standing.linkedParents)
    }

    override suspend fun parentFriends(): ParentFriends =
        FamilyWorldWire.parseParentFriends(request("GET", "/api/v1/family/friends", null))

    override suspend fun requestFriend(other: String): FriendConnection =
        FamilyWorldWire.parseConnection(
            request("POST", "/api/v1/family/friends/request", FamilyWorldWire.buildOtherBody(other)),
        )

    override suspend fun approveFriend(id: String): FriendConnection =
        FamilyWorldWire.parseConnection(
            request("POST", "/api/v1/family/friends/approve", FamilyWorldWire.buildIdBody(id)),
        )

    override suspend fun endFriend(id: String): FriendConnection =
        FamilyWorldWire.parseConnection(
            request("POST", "/api/v1/family/friends/end", FamilyWorldWire.buildIdBody(id)),
        )

    override suspend fun myReports(): List<KidReport> =
        FamilyWorldWire.parseKidReports(request("GET", "/api/v1/family/reports", null))

    override suspend fun makeReport(subjectKind: String, subjectRef: String, why: String?): KidReport =
        FamilyWorldWire.parseReport(
            request(
                "POST",
                "/api/v1/family/reports",
                FamilyWorldWire.buildReportBody(subjectKind, subjectRef, why),
            ),
        )

    override suspend fun parentReports(): ParentReports =
        FamilyWorldWire.parseParentReports(request("GET", "/api/v1/family/reports", null))

    override suspend fun dashboard(child: String): Dashboard {
        val name = java.net.URLEncoder.encode(child.trim(), "UTF-8")
        return FamilyWorldWire.parseDashboard(
            request("GET", "/api/v1/family/dashboard?child=$name", null),
        )
    }

    override suspend fun setChildPins(child: String, pins: Map<Int, String>): Map<Int, String> {
        val root = request(
            "POST",
            "/api/v1/family/pins",
            FamilyWorldWire.buildPinsBody(child, pins),
        )
        return FamilyWorldWire.parsePins(root.optJSONObject("pins"))
    }

    /** The session-carrying transport, in the house shape (HttpFamilyRepository). */
    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw FamilyWorldFailure("There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 15_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { stream ->
                        stream.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(text).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Core answered $code."
                    throw FamilyWorldFailure(message)
                }
                JSONObject(text.ifBlank { "{}" })
            } finally {
                connection.disconnect()
            }
        }
    }
}

/**
 * The sandbox [FamilyWorldRepository]: a small lab world, so the
 * family faces behave in signed-out previews and the suites can
 * walk the roads without a Core. "You" are whoever [selfName]
 * says; the lab holds one kid's world and one parent's dashboard.
 */
class FakeFamilyWorldRepository(
    private val selfName: String = "you",
    private val kid: Boolean = false,
) : FamilyWorldRepository {

    private val labFriends = mutableListOf(
        FriendConnection(
            id = "lab-friend-1", a = "you", b = "rowan", requestedBy = "you",
            aSide = true, bSide = true, aSideBy = "parenta", bSideBy = "parentb",
            state = "friends", createdAt = 100, decidedAt = 200,
        ),
    )
    private val labReports = mutableListOf<KidReport>()
    private var labPins: Map<Int, String> = mapOf(3 to "org.example.game")

    override suspend fun standing(): FamilyStanding =
        if (kid) {
            FamilyStanding(isKid = true, linkedParents = listOf("parenta", "parentb"))
        } else {
            FamilyStanding(children = listOf("kid"))
        }

    override suspend fun kidWorld(): KidWorld = KidWorld(
        friends = labFriends.filter { it.state == "friends" },
        pending = labFriends.filter { it.state == "pending" },
        familyCircle = listOf("parenta", "parentb"),
    )

    override suspend fun parentFriends(): ParentFriends = ParentFriends(
        approvals = labFriends.filter { it.state == "pending" },
        contacts = listOf(ChildContacts(child = "kid", friends = labFriends.filter { it.state == "friends" })),
    )

    override suspend fun requestFriend(other: String): FriendConnection {
        val connection = FriendConnection(
            id = "lab-friend-${labFriends.size + 1}", a = selfName, b = other.trim(),
            requestedBy = selfName, aSide = false, bSide = false,
            aSideBy = null, bSideBy = null, state = "pending",
            createdAt = 300, decidedAt = null,
        )
        labFriends += connection
        return connection
    }

    override suspend fun approveFriend(id: String): FriendConnection =
        labFriends.first { it.id == id }

    override suspend fun endFriend(id: String): FriendConnection {
        val index = labFriends.indexOfFirst { it.id == id }
        val ended = labFriends[index].copy(state = "ended", decidedAt = 400)
        labFriends[index] = ended
        return ended
    }

    override suspend fun myReports(): List<KidReport> = labReports.toList()

    override suspend fun makeReport(subjectKind: String, subjectRef: String, why: String?): KidReport {
        val report = KidReport(
            id = "lab-report-${labReports.size + 1}", reporter = selfName,
            subjectKind = subjectKind, subjectRef = subjectRef,
            why = why ?: "none", state = "received",
            createdAt = 500, updatedAt = 500,
        )
        labReports += report
        return report
    }

    override suspend fun parentReports(): ParentReports =
        ParentReports(made = labReports.toList(), about = emptyList())

    override suspend fun dashboard(child: String): Dashboard = Dashboard(
        child = child,
        contacts = listOf(
            DashContact(
                friend = "rowan", aSide = true, bSide = true,
                approvedBy = listOf("parenta", "parentb"), whenUnix = 200,
            ),
        ),
        reportsMade = labReports.toList(),
        approvals = labFriends.filter { it.state == "pending" },
        pins = labPins,
    )

    override suspend fun setChildPins(child: String, pins: Map<Int, String>): Map<Int, String> {
        labPins = pins.filterKeys { com.macksie.app.launcher.PinSpaces.canPin(it) }
        return labPins
    }
}
