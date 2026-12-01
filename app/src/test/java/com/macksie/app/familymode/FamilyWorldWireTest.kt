package com.macksie.app.familymode

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * The family roads' wire contract, in the Core's shipped shapes
 * (routes/family.rs + friends.rs + kid_reports.rs at 4f95eaf):
 * connection_json, report_json, the two readings of the friends
 * and reports lists, the dashboard — and the dashboard's pinned
 * ABSENCE: no creations field is read, ever, even when one is
 * offered. Servers win any divergence.
 */
class FamilyWorldWireTest {

    private val connectionJson = """
        {"id":"c1","a":"kida","b":"kidb","requested_by":"kida",
         "approvals":{"a_side":true,"b_side":false,"a_side_by":"parenta","b_side_by":null},
         "state":"pending","created_at":100,"decided_at":null}
    """.trimIndent()

    @Test
    fun connectionParsesWithItsSides() {
        val connection = FamilyWorldWire.parseConnection(JSONObject(connectionJson))
        assertEquals("c1", connection.id)
        assertEquals("kidb", connection.other("kida"))
        assertEquals("kida", connection.other("kidb"))
        assertTrue(connection.aSide)
        assertFalse(connection.bSide)
        assertEquals(listOf("parenta"), connection.approvedBy)
        assertEquals("pending", connection.state)
        assertNull(connection.decidedAt)
    }

    @Test
    fun kidFriendsParseIntoThePickerWorld() {
        val root = JSONObject(
            """{"friends":[$connectionJson],"pending":[]}""",
        )
        val world = FamilyWorldWire.parseKidFriends(root, listOf("parenta", "parentb"))
        assertEquals(1, world.friends.size)
        // Family first, then friends — each name once, never me.
        val root2 = JSONObject(
            """{"friends":[{"id":"c2","a":"kida","b":"rowan","requested_by":"rowan",
               "approvals":{"a_side":true,"b_side":true,"a_side_by":"parenta","b_side_by":"parentc"},
               "state":"friends","created_at":90,"decided_at":95}],"pending":[]}""",
        )
        val world2 = FamilyWorldWire.parseKidFriends(root2, listOf("parenta", "parentb"))
        assertEquals(listOf("parenta", "parentb", "rowan"), world2.pickerNames("kida"))
        assertTrue(world.pending.isEmpty())
    }

    @Test
    fun parentFriendsParseQueueAndContacts() {
        val root = JSONObject(
            """{"approvals":[$connectionJson],
                "contacts":[{"child":"kida","friends":[]}]}""",
        )
        val parent = FamilyWorldWire.parseParentFriends(root)
        assertEquals(1, parent.approvals.size)
        assertEquals("kida", parent.contacts[0].child)
        assertTrue(parent.contacts[0].friends.isEmpty())
    }

    @Test
    fun reportBodyOmitsTheWhyUnlessPicked() {
        val bare = FamilyWorldWire.buildReportBody("talk", "rowan", null)
        assertEquals("talk", bare.getString("subject_kind"))
        assertEquals("rowan", bare.getString("subject_ref"))
        assertFalse(bare.has("why"))
        val noPick = FamilyWorldWire.buildReportBody("talk", "rowan", "none")
        assertFalse(noPick.has("why"))
        val picked = FamilyWorldWire.buildReportBody("member", "someone", "scares")
        assertEquals("scares", picked.getString("why"))
    }

    @Test
    fun reportsParseForKidAndParentReadings() {
        val report = """
            {"id":"r1","reporter":"kida","subject_kind":"talk","subject_ref":"rowan",
             "why":"mean","state":"looking","created_at":100,"updated_at":120}
        """.trimIndent()
        val mine = FamilyWorldWire.parseKidReports(JSONObject("""{"reports":[$report]}"""))
        assertEquals(1, mine.size)
        assertEquals("looking", mine[0].state)
        assertEquals("A grown-up is looking.", FamilyMode.stoneWords(mine[0].state))
        val parent = FamilyWorldWire.parseParentReports(
            JSONObject("""{"made":[$report],"about":[]}"""),
        )
        assertEquals(1, parent.made.size)
        assertTrue(parent.about.isEmpty())
    }

    @Test
    fun standingReadsKidFromTheLinkAndParentFromTheChildren() {
        val kid = FamilyWorldWire.parseStanding(
            JSONObject("""{"account_name":"kida"}"""),
            JSONObject(
                """{"children":[],"own_link":{"linked_parents":[
                   {"parent":"parenta","attested_at":1},{"parent":"parentb","attested_at":2}],
                   "birth_year":2018,"shop_parent":"parenta","created_at":1,
                   "graduation_pending_by":null}}""",
            ),
        )
        assertTrue(kid.isKid)
        assertEquals(listOf("parenta", "parentb"), kid.linkedParents)

        val parent = FamilyWorldWire.parseStanding(
            JSONObject("""{"account_name":"parenta"}"""),
            JSONObject(
                """{"children":[{"child":"kida","birth_year":2018,"shop_parent":"parenta",
                   "linked_parents":["parenta"],"graduation_pending_by":null}],"own_link":null}""",
            ),
        )
        assertFalse(parent.isKid)
        assertEquals(listOf("kida"), parent.children)
        assertTrue(parent.hasLinkedKids)

        val grown = FamilyWorldWire.parseStanding(
            JSONObject("""{"account_name":"knight"}"""),
            JSONObject("""{"children":[],"own_link":null}"""),
        )
        assertFalse(grown.isKid)
        assertFalse(grown.hasLinkedKids)
    }

    @Test
    fun standingAlsoReadsTheClassWordWhenMeSpeaksIt() {
        val kid = FamilyWorldWire.parseStanding(
            JSONObject("""{"account_name":"kida","is_family":true}"""),
            null,
        )
        assertTrue(kid.isKid)
        val kid2 = FamilyWorldWire.parseStanding(
            JSONObject("""{"account_name":"kida","family":true}"""),
            JSONObject("""{"children":[],"own_link":null}"""),
        )
        assertTrue(kid2.isKid)
    }

    @Test
    fun dashboardParsesAndIgnoresACreationsField() {
        // The §4 ladder is a later slice: a dashboard answer that
        // carries a creations-shaped field is parsed for what
        // §1.2 names — contacts, reports, approvals, pins — and
        // the field is ignored, not surfaced, not stored.
        val root = JSONObject(
            """
            {"child":"kida",
             "contacts":[{"friend":"rowan","approved_by_sides":{"a_side":true,"b_side":true},
                          "approved_by":["parenta","parentc"],"when":200}],
             "reports":{"made":[{"id":"r1","reporter":"kida","subject_kind":"talk",
                                 "subject_ref":"rowan","why":"none","state":"received",
                                 "created_at":100,"updated_at":100}],
                        "about":[]},
             "approvals":[$connectionJson],
             "pins":{"3":"org.example.game","30":"org.example.maps"},
             "creations":[{"id":"x1","name":"a drawing"}]}
            """.trimIndent(),
        )
        val dashboard = FamilyWorldWire.parseDashboard(root)
        assertEquals("kida", dashboard.child)
        assertEquals(1, dashboard.contacts.size)
        assertEquals("rowan", dashboard.contacts[0].friend)
        assertEquals(listOf("parenta", "parentc"), dashboard.contacts[0].approvedBy)
        assertEquals(200L, dashboard.contacts[0].whenUnix)
        assertEquals(1, dashboard.reportsMade.size)
        assertEquals(1, dashboard.approvals.size)
        assertEquals(
            mapOf(3 to "org.example.game", 30 to "org.example.maps"),
            dashboard.pins,
        )
    }

    @Test
    fun pinsBodyKeepsOnlyLawfulSpaces() {
        val body = FamilyWorldWire.buildPinsBody(
            "kida",
            mapOf(
                3 to "org.example.game",
                22 to "org.example.du",
                33 to "org.example.centre",
                30 to "org.example.maps",
                9 to "not a package!!",
            ),
        )
        assertEquals("kida", body.getString("child"))
        val pins = body.getJSONObject("pins")
        assertEquals(2, pins.length())
        assertEquals("org.example.game", pins.getString("3"))
        assertEquals("org.example.maps", pins.getString("30"))
        assertFalse(pins.has("22"))
        assertFalse(pins.has("33"))
    }

    @Test
    fun parsersShrugAtMissingFields() {
        val world = FamilyWorldWire.parseKidFriends(JSONObject("{}"), emptyList())
        assertTrue(world.friends.isEmpty())
        val dashboard = FamilyWorldWire.parseDashboard(JSONObject("{}"))
        assertEquals("", dashboard.child)
        assertTrue(dashboard.contacts.isEmpty())
        assertTrue(dashboard.pins.isEmpty())
        val standing = FamilyWorldWire.parseStanding(null, null)
        assertFalse(standing.isKid)
    }
}
