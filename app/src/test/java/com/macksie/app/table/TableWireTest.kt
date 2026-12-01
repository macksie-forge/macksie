package com.macksie.app.table

import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

class TableWireTest {

    @Test
    fun conductCasesParseWithKindSubjectReasonAndCited() {
        val warning = parseTableCase(
            JSONObject(
                """{"id":7,"message_id":0,"from":"knight",
                   "body":"A pattern of removed words.","flagged_by":"dame",
                   "status":"open","kind":"warning","cited":[3,5],
                   "votes":[{"member":"dame","verdict":"remove"}]}""",
            ),
        )
        assertTrue(warning.isConduct)
        assertEquals("warning", warning.kind)
        assertEquals("knight", warning.from)
        assertEquals("A pattern of removed words.", warning.body)
        assertEquals(listOf(3L, 5L), warning.cited)
        assertEquals(0L, warning.messageId)

        val demotion = parseTableCase(
            JSONObject(
                """{"id":9,"message_id":0,"from":"knight","body":"Warned, and continued.",
                   "status":"open","kind":"demotion","cited":[7,8],"votes":[]}""",
            ),
        )
        assertTrue(demotion.isConduct)
        assertEquals("demotion", demotion.kind)
        assertEquals("", demotion.flaggedBy)

        val restoration = parseTableCase(
            JSONObject(
                """{"id":11,"message_id":0,"from":"knight","body":"I knock to climb back.",
                   "status":"open","kind":"restoration","cited":[9],"votes":[]}""",
            ),
        )
        assertTrue(restoration.isConduct)
        assertEquals("restoration", restoration.kind)
    }

    @Test
    fun oldTalkRecordsReadAsOrdinaryCases() {
        val talk = parseTableCase(
            JSONObject(
                """{"id":4,"message_id":42,"from":"dame","body":"some words",
                   "flagged_by":"knight","status":"kept",
                   "votes":[{"member":"knight","verdict":"keep"}]}""",
            ),
        )
        assertFalse(talk.isConduct)
        assertEquals("", talk.kind)
        assertTrue(talk.cited.isEmpty())
        assertEquals(42L, talk.messageId)
        assertEquals("keep", talk.votes[0].verdict)
        assertNull(talk.category)
        assertTrue(talk.panel.isEmpty())
        assertNull(talk.appeal)
    }

    @Test
    fun huntCaseParsesCategoryHashQuarantinePanelAndClock() {
        val c = parseTableCase(JSONObject(
            """{"id":20,"message_id":99,"from":"mallory","body":"SEALED","flagged_by":"knight","status":"open","kind":"hunt","category":"child_safety","content_hash":"ab12cd34ef56","quarantined":true,"quarantined_at_unix":1700000100,"opened_at_unix":1700000000,"panel":{"members":["knight","dame"],"basis":"lot","drawn_at_unix":1700000050},"clock":{"stage":"hunt_review","due_at_unix":1700086400,"overdue":false},"statements":[{"member":"knight","words":"I saw it flagged","at_unix":1700000200}],"votes":[{"member":"dame","verdict":"remove","reason":"clear","at_unix":1700000300}]}"""
        ))
        assertTrue(c.isHunt)
        assertEquals("child_safety", c.category)
        assertEquals("ab12cd34ef56", c.contentHash)
        assertTrue(c.quarantined)
        assertEquals(listOf("knight","dame"), c.panel)
        assertEquals("hunt_review", c.clockStage)
        assertEquals(1700086400L, c.clockDueAt)
        assertFalse(c.clockOverdue)
        assertEquals(1700000000L, c.openedAtUnix)
        assertEquals("knight", c.statements[0].member)
        assertEquals("clear", c.votes[0].reason)
    }

    @Test
    fun ledgerVerdictParsesGroundReasonPanelSanctionAndMinority() {
        val e = parseTableLedgerEntry(JSONObject(
            """{"seq":5,"kind":"verdict","case_id":3,"actor":"knight","verdict":"remove","ground":"spam_fraud","reason":"selling fakes","sanction":"demotion","panel":["knight","dame"],"minority_notes":[{"member":"dame","reason":"not enough"}],"mark_counts":{"rise":1,"sink":2,"witness":0,"protect":0,"flag":1,"dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0},"net_sink":2}"""
        ))
        assertEquals("spam_fraud", e.ground)
        assertEquals("selling fakes", e.reason)
        assertEquals("demotion", e.sanction)
        assertEquals(listOf("knight","dame"), e.panel)
        assertEquals(listOf("dame: not enough"), e.minorityNotes)
        assertEquals(2L, e.netSink)
        assertEquals(2L, e.markCounts.sink)
        assertEquals(1L, e.markCounts.rise)
    }

    @Test
    fun huntLedgerLineParses() {
        val e = parseTableLedgerEntry(JSONObject(
            """{"seq":6,"kind":"hunt_quarantine","case_id":20,"actor":"dame","category":"child_safety","content_hash":"ab12cd34"}"""
        ))
        assertEquals("hunt_quarantine", e.kind)
        assertEquals("child_safety", e.category)
        assertEquals("ab12cd34", e.contentHash)
    }

    @Test
    fun voteBodyCarriesReasonAndGround() {
        val body = buildVotePayload(3L, "remove", "selling fakes", "spam_fraud")
        assertEquals(3L, body.getLong("case_id"))
        assertEquals("remove", body.getString("verdict"))
        assertEquals("selling fakes", body.getString("reason"))
        assertEquals("spam_fraud", body.getString("ground"))
        val keep = buildVotePayload(3L, "keep", "fine", null)
        assertFalse(keep.has("ground"))
    }

    @Test
    fun appealVoteBodyCarriesReason() {
        val body = buildAppealVotePayload(3L, "restore", "new panel should keep")
        assertEquals("restore", body.getString("verdict"))
        assertEquals("new panel should keep", body.getString("reason"))
    }

    @Test
    fun statementBodyCarriesWords() {
        val body = buildStatementPayload(3L, "my side")
        assertEquals(3L, body.getLong("case_id"))
        assertEquals("my side", body.getString("words"))
    }

    @Test
    fun huntRecordParsesSealedRecord() {
        val r = parseHuntRecord(JSONObject(
            """{"case_id":20,"category":"child_safety","content_hash":"ab12cd34ef","quarantined":true,"quarantined_at_unix":1700000100,"from":"mallory","flagged_by":"knight","status":"open","report":{"procedure":"counsel_pending","note":"Hold for counsel."},"evidence":{"preserved_at_unix":1700000200,"preserved_by":"dame","checklist":{"preservation_confirmed_by":"dame","freeze_confirmed_by":null,"verified_by":"knight"},"access_log":[{"member":"knight","at_unix":1700000300,"what":"read the record"}]}}"""
        ))
        assertEquals(20L, r.caseId)
        assertEquals("counsel_pending", r.report.procedure)
        assertEquals("Hold for counsel.", r.report.note)
        assertEquals("dame", r.evidence.preservedBy)
        assertEquals("dame", r.evidence.checklist.preservationConfirmedBy)
        assertNull(r.evidence.checklist.freezeConfirmedBy)
        assertEquals("knight", r.evidence.checklist.verifiedBy)
        assertEquals("knight", r.evidence.accessLog[0].member)
        assertTrue(r.quarantined)
    }

    @Test
    fun accountingAndSnapshotParse() {
        val snap = parseTableSnapshot(JSONObject(
            """{"member":"knight","seated":true,"seats":["knight"],"duty":["knight"],"cases":[],"ledger":[],"marks":[],"accounting":{"cases_opened":4,"verdicts":3,"removals":2,"keeps":1,"by_ground":{"spam_fraud":2},"collapses":1,"uncollapses":0,"hunt_quarantines":1,"hunt_escalations":1,"appeals_opened":1,"appeals_restored":1,"appeals_upheld":0}}"""
        ))
        assertEquals(listOf("knight"), snap.duty)
        assertEquals(4L, snap.accounting.casesOpened)
        assertEquals(2L, snap.accounting.byGround["spam_fraud"])
        assertEquals(1L, snap.accounting.huntQuarantines)
        assertEquals(1L, snap.accounting.appealsRestored)
    }

    @Test
    fun placeCasesParseTheirCourt() {
        // A chapter case (Commons Slice 3): the place rides
        // the case, and the state answer's court names it.
        val chapter = parseTableCase(JSONObject(
            """{"id":12,"message_id":9,"from":"c04","body":"words","flagged_by":"c05","status":"open","kind":"ordinary","votes":[],"place_id":"pl:US:FL:Okaloosa:4152311","court":{"kind":"chapter","place_id":"pl:US:FL:Okaloosa:4152311","place_name":"Crestview","carried_by":null}}"""
        ))
        assertEquals("pl:US:FL:Okaloosa:4152311", chapter.placeId)
        assertEquals("chapter", chapter.courtKind)
        assertEquals("Before the chapter of Crestview.", courtLine(chapter))

        val trustee = parseTableCase(JSONObject(
            """{"id":13,"message_id":10,"from":"c06","body":"words","flagged_by":"t1","status":"open","kind":"ordinary","votes":[],"place_id":"pl:US:FL:Okaloosa:4152758","trustee":true,"court":{"kind":"trustee","place_id":"pl:US:FL:Okaloosa:4152758","place_name":"Niceville","carried_by":null}}"""
        ))
        assertEquals(
            "A case of Niceville — held in trust by the founding Table.",
            courtLine(trustee),
        )

        val carried = parseTableCase(JSONObject(
            """{"id":14,"message_id":11,"from":"c06","body":"words","flagged_by":"c05","status":"open","kind":"ordinary","votes":[],"place_id":"pl:US:FL:Okaloosa:4152311","carried_by":"c07","court":{"kind":"carried","place_id":"pl:US:FL:Okaloosa:4152311","place_name":"Crestview","carried_by":"c07"}}"""
        ))
        assertEquals("c07", carried.carriedBy)
        assertEquals(
            "A case of Crestview — carried up to the founding Table by c07.",
            courtLine(carried),
        )

        // A founding case names no court.
        val founding = parseTableCase(JSONObject(
            """{"id":15,"message_id":12,"from":"knight","body":"words","flagged_by":"dame","status":"open","kind":"ordinary","votes":[]}"""
        ))
        assertNull(founding.placeId)
        assertNull(courtLine(founding))

        // The carried line parses in the ledger.
        val entry = parseTableLedgerEntry(JSONObject(
            """{"seq":9,"kind":"carried","case_id":14,"actor":"c07","at_unix":1700000400}"""
        ))
        assertEquals("carried", entry.kind)
        assertEquals("c07", entry.actor)
    }

    @Test
    fun carryBodyCarriesTheCase() {
        assertEquals(14L, buildCarryPayload(14).getLong("case_id"))
    }

    @Test
    fun appealParsesOnCase() {
        val c = parseTableCase(JSONObject(
            """{"id":8,"message_id":5,"from":"knight","body":"words","flagged_by":"dame","status":"removed","kind":"ordinary","votes":[],"appeal":{"by":"knight","opened_at_unix":1700000000,"status":"open","panel":{"members":["dame"]},"votes":[{"member":"dame","verdict":"restore","reason":"fair","at_unix":1700000100}]}}"""
        ))
        assertEquals("open", c.appeal?.status)
        assertEquals(listOf("dame"), c.appeal?.panel)
        assertEquals("restore", c.appeal?.votes?.get(0)?.verdict)
        assertEquals("fair", c.appeal?.votes?.get(0)?.reason)
    }

    @Test
    fun photoCaseParsesItsReferenceAndScreenFlags() {
        // The Core's true shape: the photo reference carries
        // owner, specimen and path; the asker is flagged_by;
        // the specimen's name and the screen's sentences ride
        // in the body's evidence sentence.
        val nested = parseTableCase(JSONObject(
            """{"id":30,"message_id":0,"from":"ada","body":"A photograph of Barnaby (Inbox/2026-11/barnaby.jpg), asked onto the public shelf by ada. Public photos show only the thing itself — no people, ever. A person may be in this photo.","flagged_by":"ada","status":"open","kind":"photo","votes":[],"photo":{"owner":"ada","specimen_id":"t3","photo_path":"Inbox/2026-11/barnaby.jpg"}}"""
        ))
        assertTrue(nested.isPhoto)
        assertFalse(nested.isConduct)
        assertFalse(nested.isHunt)
        assertEquals("ada", nested.photoOwner)
        assertEquals("t3", nested.photoSpecimenId)
        assertEquals("Inbox/2026-11/barnaby.jpg", nested.photoPath)
        assertEquals("ada", nested.flaggedBy)
        assertTrue(nested.body.contains("Barnaby"))
        assertTrue(nested.body.contains("A person may be in this photo."))

        // A Hunt photo case keeps kind "hunt" and still
        // carries its photo reference — and is a photo case
        // for the vote and the appeal bar.
        val huntPhoto = parseTableCase(JSONObject(
            """{"id":33,"message_id":0,"from":"ada","body":"","flagged_by":"bob","status":"open","kind":"hunt","category":"child_safety","content_hash":"ab12cd34","votes":[],"photo":{"owner":"ada","specimen_id":"t3","photo_path":"Inbox/2026-11/barnaby.jpg"}}"""
        ))
        assertTrue(huntPhoto.isHunt)
        assertTrue(huntPhoto.isPhoto)
        assertEquals("Inbox/2026-11/barnaby.jpg", huntPhoto.photoPath)

        // The flat shape reads the same.
        val flat = parseTableCase(JSONObject(
            """{"id":31,"message_id":0,"from":"ada","body":"","flagged_by":"ada","status":"open","kind":"photo","votes":[],"photo_owner":"ada","specimen_id":"t4","photo_path":"Inbox/x.jpg","screen_flags":[]}"""
        ))
        assertTrue(flat.isPhoto)
        assertEquals("ada", flat.photoOwner)
        assertEquals("t4", flat.photoSpecimenId)
        assertEquals("Inbox/x.jpg", flat.photoPath)
        assertTrue(flat.screenFlags.isEmpty())

        // A decided photo case is never among the appealable:
        // photo cases are not appealable.
        val snap = parseTableSnapshot(JSONObject(
            """{"member":"ada","seated":true,"seats":["ada"],"cases":[{"id":32,"message_id":0,"from":"ada","body":"Barnaby","flagged_by":"ada","status":"removed","kind":"photo","votes":[]}],"ledger":[]}"""
        ))
        assertTrue(snap.appealable.isEmpty())
    }
}
