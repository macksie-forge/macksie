package com.macksie.app.familymode

import com.macksie.app.launcher.PinSpaces
import org.json.JSONArray
import org.json.JSONObject

/**
 * The family version's world, as the Core's family roads speak
 * it (the Core half, commit 4f95eaf): friends between kids with
 * a parent's yes on each side, the THIS FEELS BAD reports and
 * their stones, the parent dashboard of §1.2, and a parent's
 * hand on a child's Drawer pins.
 *
 * The standing itself is read from two roads: `/accounts/me`
 * (which may name the family class outright, as `is_family` or
 * `family`, when the Core speaks it) and `/accounts/family`
 * (whose `own_link` standing on the answer IS the kid mark —
 * every kid account is born linked, §1.1 — and whose `children`
 * name the member's linked kids). Either road naming the class
 * is enough; neither naming it means a grown-up account.
 */

/** The signed-in member's family standing. */
data class FamilyStanding(
    /** This account stands in the family version. */
    val isKid: Boolean = false,
    /** The grown-ups linked to this kid (empty for grown-ups). */
    val linkedParents: List<String> = emptyList(),
    /** The names of the kids linked to this member, when the
     *  member is a parent. Empty for kids and for most members. */
    val children: List<String> = emptyList(),
) {
    val hasLinkedKids: Boolean get() = children.isNotEmpty()
}

/** One friend connection, as the Core's `connection_json` speaks it. */
data class FriendConnection(
    val id: String,
    val a: String,
    val b: String,
    val requestedBy: String,
    val aSide: Boolean,
    val bSide: Boolean,
    val aSideBy: String?,
    val bSideBy: String?,
    /** pending | friends | ended */
    val state: String,
    val createdAt: Long,
    val decidedAt: Long?,
) {
    /** The other end of the connection, from [me]'s seat. */
    fun other(me: String): String = if (me == a) b else a

    /** The parents who said yes, in the order the sides stand. */
    val approvedBy: List<String> get() = listOfNotNull(aSideBy, bSideBy).distinct()
}

/** One report a kid made — a stone at the Table (§5). */
data class KidReport(
    val id: String,
    val reporter: String,
    val subjectKind: String,
    val subjectRef: String,
    /** stranger | scares | mean | none */
    val why: String,
    /** received | looking | handled */
    val state: String,
    val createdAt: Long,
    val updatedAt: Long,
)

/** A kid's world for the pickers: family + approved friends. */
data class KidWorld(
    val friends: List<FriendConnection> = emptyList(),
    val pending: List<FriendConnection> = emptyList(),
    /** The kid's family circle, from their own link: the
     *  grown-ups linked to them. (Siblings stand in the circle
     *  at the Core, but no road names them to the kid — the
     *  picker offers the world the roads can name.) */
    val familyCircle: List<String> = emptyList(),
) {
    /** Everyone the kid may pick to talk or write to: family
     *  first, then approved friends, each name once. */
    fun pickerNames(me: String): List<String> =
        (familyCircle + friends.map { it.other(me) }).filter { it.isNotBlank() && it != me }.distinct()
}

/** A parent's reading of the friend roads. */
data class ParentFriends(
    /** The approvals queue, across every linked kid. */
    val approvals: List<FriendConnection> = emptyList(),
    /** Each linked kid with their standing friends. */
    val contacts: List<ChildContacts> = emptyList(),
)

data class ChildContacts(
    val child: String,
    val friends: List<FriendConnection> = emptyList(),
)

/** A parent's reading of the report roads. */
data class ParentReports(
    val made: List<KidReport> = emptyList(),
    val about: List<KidReport> = emptyList(),
)

/** One contact on a child's dashboard (§1.2). */
data class DashContact(
    val friend: String,
    val aSide: Boolean,
    val bSide: Boolean,
    val approvedBy: List<String>,
    /** The moment both sides stood, when the Core speaks it. */
    val whenUnix: Long?,
)

/**
 * One child's dashboard (§1.2): contacts, reports, the approvals
 * queue, and the child's pins. There is NO creations field —
 * the §4 widening ladder is a later slice and its store is not
 * invented here; a creations-shaped field on the wire, if one
 * ever appears, is ignored by the parser (pinned by the suites).
 */
data class Dashboard(
    val child: String,
    val contacts: List<DashContact> = emptyList(),
    val reportsMade: List<KidReport> = emptyList(),
    val reportsAbout: List<KidReport> = emptyList(),
    val approvals: List<FriendConnection> = emptyList(),
    val pins: Map<Int, String> = emptyMap(),
)

/** The family wire shapes, parsed null-tolerantly the house way. */
object FamilyWorldWire {

    // ---- Standing ----

    fun parseStanding(me: JSONObject?, family: JSONObject?): FamilyStanding {
        var isKid = false
        if (me != null) {
            if (!me.isNull("is_family")) isKid = me.optBoolean("is_family")
            if (!isKid && !me.isNull("family")) isKid = me.optBoolean("family")
        }
        val parents = mutableListOf<String>()
        var children = emptyList<String>()
        if (family != null) {
            val ownLink = family.optJSONObject("own_link")
            if (ownLink != null) {
                isKid = true
                val links = ownLink.optJSONArray("linked_parents")
                if (links != null) {
                    for (i in 0 until links.length()) {
                        val entry = links.optJSONObject(i)
                        val name = entry?.optString("parent")?.takeIf { it.isNotBlank() }
                            ?: links.optString(i).takeIf { it.isNotBlank() }
                        if (name != null) parents += name
                    }
                }
            }
            val kids = family.optJSONArray("children")
            if (kids != null) {
                children = (0 until kids.length()).mapNotNull { i ->
                    kids.optJSONObject(i)?.optString("child")?.takeIf { it.isNotBlank() }
                }
            }
        }
        return FamilyStanding(
            isKid = isKid,
            linkedParents = parents.distinct(),
            children = children,
        )
    }

    // ---- Friends ----

    fun parseConnection(json: JSONObject): FriendConnection {
        val approvals = json.optJSONObject("approvals")
        return FriendConnection(
            id = json.optString("id"),
            a = json.optString("a"),
            b = json.optString("b"),
            requestedBy = json.optString("requested_by"),
            aSide = approvals?.optBoolean("a_side") ?: false,
            bSide = approvals?.optBoolean("b_side") ?: false,
            aSideBy = approvals?.optString("a_side_by")?.takeIf { it.isNotBlank() },
            bSideBy = approvals?.optString("b_side_by")?.takeIf { it.isNotBlank() },
            state = json.optString("state"),
            createdAt = json.optLong("created_at"),
            decidedAt = if (json.isNull("decided_at")) null else json.optLong("decided_at").takeIf { it > 0 },
        )
    }

    fun parseConnections(array: JSONArray?): List<FriendConnection> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            array.optJSONObject(i)?.let { parseConnection(it) }
        }.filter { it.id.isNotBlank() }
    }

    /** The kid's reading of GET /family/friends. */
    fun parseKidFriends(root: JSONObject, familyCircle: List<String>): KidWorld = KidWorld(
        friends = parseConnections(root.optJSONArray("friends")),
        pending = parseConnections(root.optJSONArray("pending")),
        familyCircle = familyCircle,
    )

    /** The parent's reading of GET /family/friends. */
    fun parseParentFriends(root: JSONObject): ParentFriends {
        val contacts = mutableListOf<ChildContacts>()
        val array = root.optJSONArray("contacts")
        if (array != null) {
            for (i in 0 until array.length()) {
                val entry = array.optJSONObject(i) ?: continue
                contacts += ChildContacts(
                    child = entry.optString("child"),
                    friends = parseConnections(entry.optJSONArray("friends")),
                )
            }
        }
        return ParentFriends(
            approvals = parseConnections(root.optJSONArray("approvals")),
            contacts = contacts.filter { it.child.isNotBlank() },
        )
    }

    fun buildOtherBody(other: String): JSONObject =
        JSONObject().put("other", other.trim())

    fun buildIdBody(id: String): JSONObject =
        JSONObject().put("id", id.trim())

    // ---- Reports ----

    fun parseReport(json: JSONObject): KidReport = KidReport(
        id = json.optString("id"),
        reporter = json.optString("reporter"),
        subjectKind = json.optString("subject_kind"),
        subjectRef = json.optString("subject_ref"),
        why = json.optString("why").ifBlank { "none" },
        state = json.optString("state").ifBlank { "received" },
        createdAt = json.optLong("created_at"),
        updatedAt = json.optLong("updated_at"),
    )

    fun parseReports(array: JSONArray?): List<KidReport> {
        if (array == null) return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            array.optJSONObject(i)?.let { parseReport(it) }
        }.filter { it.id.isNotBlank() }
    }

    /** The kid's reading of GET /family/reports: `{reports}`. */
    fun parseKidReports(root: JSONObject): List<KidReport> =
        parseReports(root.optJSONArray("reports"))

    /** The parent's reading of GET /family/reports: `{made, about}`. */
    fun parseParentReports(root: JSONObject): ParentReports = ParentReports(
        made = parseReports(root.optJSONArray("made")),
        about = parseReports(root.optJSONArray("about")),
    )

    /**
     * The report road's body. The why rides only when the kid
     * picked one — the tap alone is complete, and the Core reads
     * a missing why as none.
     */
    fun buildReportBody(subjectKind: String, subjectRef: String, why: String?): JSONObject {
        val body = JSONObject()
            .put("subject_kind", subjectKind.trim())
            .put("subject_ref", subjectRef.trim())
        if (!why.isNullOrBlank() && why != "none") body.put("why", why.trim())
        return body
    }

    // ---- Dashboard + pins ----

    fun parsePins(json: JSONObject?): Map<Int, String> {
        if (json == null) return emptyMap()
        val pins = mutableMapOf<Int, String>()
        val keys = json.keys()
        while (keys.hasNext()) {
            val key = keys.next()
            key.toIntOrNull()?.let { space ->
                val pkg = json.optString(key)
                if (pkg.isNotBlank()) pins[space] = pkg
            }
        }
        return pins
    }

    /**
     * The dashboard's shape. Unknown fields are ignored by
     * construction — most of all a creations-shaped one: the
     * ladder is a later slice, and this face does not invent it.
     */
    fun parseDashboard(root: JSONObject): Dashboard {
        val contacts = mutableListOf<DashContact>()
        val array = root.optJSONArray("contacts")
        if (array != null) {
            for (i in 0 until array.length()) {
                val entry = array.optJSONObject(i) ?: continue
                val sides = entry.optJSONObject("approved_by_sides")
                val by = mutableListOf<String>()
                val byArray = entry.optJSONArray("approved_by")
                if (byArray != null) {
                    for (j in 0 until byArray.length()) {
                        byArray.optString(j).takeIf { it.isNotBlank() }?.let { by += it }
                    }
                }
                contacts += DashContact(
                    friend = entry.optString("friend"),
                    aSide = sides?.optBoolean("a_side") ?: false,
                    bSide = sides?.optBoolean("b_side") ?: false,
                    approvedBy = by.distinct(),
                    whenUnix = if (entry.isNull("when")) null
                        else entry.optLong("when").takeIf { it > 0 },
                )
            }
        }
        val reports = root.optJSONObject("reports")
        return Dashboard(
            child = root.optString("child"),
            contacts = contacts.filter { it.friend.isNotBlank() },
            reportsMade = parseReports(reports?.optJSONArray("made")),
            reportsAbout = parseReports(reports?.optJSONArray("about")),
            approvals = parseConnections(root.optJSONArray("approvals")),
            pins = parsePins(root.optJSONObject("pins")),
        )
    }

    /**
     * The pins road's body. Only lawful pin spaces ride — 1..32,
     * never 33 (the centre) and never 22 (Dù's post) — exactly
     * the Core's own validation, applied before the asking.
     */
    fun buildPinsBody(child: String, pins: Map<Int, String>): JSONObject {
        val inner = JSONObject()
        pins.entries
            .filter { (space, pkg) -> PinSpaces.canPin(space) && PinSpaces.isPackageNameLike(pkg) }
            .sortedBy { it.key }
            .forEach { (space, pkg) -> inner.put(space.toString(), pkg) }
        return JSONObject()
            .put("child", child.trim())
            .put("pins", inner)
    }
}
