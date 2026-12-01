package com.macksie.app.family

import org.json.JSONObject

/**
 * MY FAMILY (completion item (g), with KIDS-MODE.md): a child
 * account is born linked to its parent — born, not converted.
 * The parent names the child, states the birth year, and attests.
 * `linked_parents` is a LIST from the first shape: a second
 * parent links on the same road, and either parent can unlink
 * their own link at once, nobody else's.
 *
 * Graduation is two keys like everything grown-up here: a parent
 * offers it, the young member accepts it in their own words.
 */

/** One child standing in the family, with every parent linked to them. */
data class FamilyChild(
    val name: String,
    val birthYear: Int?,
    val linkedParents: List<String>,
    /** The parent who holds the child's shop road (KIDS-MODE §6). */
    val shopParent: String? = null,
    /** A graduation stands offered to this child, waiting on their word. */
    val graduationStanding: Boolean = false,
)

/**
 * What bringing a child in hands back: the child's own single-use
 * activation code, shown exactly once — the same hand-off as an
 * invite's code. The child walks the door with it themselves.
 */
data class FamilyBringIn(
    val child: String,
    val code: String,
    val expiresAtMillis: Long,
)

/** The family as the signed-in member reads it. */
data class FamilyView(
    val children: List<FamilyChild>,
    /**
     * This member is a young member and a graduation stands
     * offered to THEM — the accept prompt is theirs to read.
     */
    val myGraduationStanding: Boolean = false,
)

interface FamilyRepository {

    /** The whole family, read fresh. */
    suspend fun family(): FamilyView

    /**
     * Bring a child in: name + birth year + the attestation. The
     * attestation must be a spoken YES — [attested] false is
     * refused here before the road is even walked. The answer
     * carries the child's activation code, shown once.
     */
    suspend fun bringIn(childName: String, birthYear: Int, attested: Boolean): FamilyBringIn

    /**
     * Link ME to a child — the second parent's road. It carries
     * its own attestation (the Core records it, timestamped):
     * [attested] false is refused before the road is walked.
     */
    suspend fun link(childName: String, attested: Boolean): FamilyView

    /** Unlink ME from a child: instant, and only my own link. */
    suspend fun unlink(childName: String): FamilyView

    /** Offer a child their graduation (they accept it themselves). */
    suspend fun graduate(childName: String): FamilyView

    /** The young member's own word: accept the graduation offered to me. */
    suspend fun acceptGraduation(): FamilyView
}

/** The family wire shapes, parsed null-tolerantly the house way. */
object FamilyWire {

    fun parseChild(json: JSONObject): FamilyChild {
        // The Core's FamilyChildView: {child, birth_year,
        // shop_parent, linked_parents: [names],
        // graduation_pending_by: name | null}.
        val parentsJson = json.optJSONArray("linked_parents") ?: json.optJSONArray("parents")
        val parents = if (parentsJson == null) {
            emptyList()
        } else {
            (0 until parentsJson.length()).map { parentsJson.optString(it) }
                .filter { it.isNotBlank() }
        }
        val graduation = json.optJSONObject("graduation")
        return FamilyChild(
            name = json.optString("child")
                .ifBlank { json.optString("name") }
                .ifBlank { json.optString("child_name") },
            birthYear = if (json.isNull("birth_year")) null
                else json.optInt("birth_year").takeIf { it > 0 },
            linkedParents = parents,
            shopParent = json.optString("shop_parent").takeIf { it.isNotBlank() },
            graduationStanding = !json.isNull("graduation_pending_by") &&
                json.optString("graduation_pending_by").isNotBlank() ||
                (graduation?.optBoolean("standing") ?: json.optBoolean("graduation_standing")),
        )
    }

    fun parseFamily(root: JSONObject): FamilyView {
        val array = root.optJSONArray("children") ?: root.optJSONArray("kids")
        val children = if (array == null) {
            emptyList()
        } else {
            (0 until array.length()).mapNotNull { index ->
                array.optJSONObject(index)?.let { parseChild(it) }
            }.filter { it.name.isNotBlank() }
        }
        // The member's own link, when they stand as someone's
        // child: the Core's FamilyView carries it as `own_link`,
        // a FamilyLink whose graduation_pending_by names the
        // parent who set their graduation standing.
        val ownLink = root.optJSONObject("own_link")
        val myGraduation = root.optJSONObject("graduation")
        return FamilyView(
            children = children,
            myGraduationStanding = ownLink != null &&
                !ownLink.isNull("graduation_pending_by") &&
                ownLink.optString("graduation_pending_by").isNotBlank() ||
                (myGraduation?.optBoolean("standing")
                    ?: root.optBoolean("graduation_standing")),
        )
    }
}
