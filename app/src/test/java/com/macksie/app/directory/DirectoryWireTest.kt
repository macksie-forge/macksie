package com.macksie.app.directory

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test
import java.io.IOException

/**
 * The directory wire, against the Core's own fixture bodies
 * (core/tests/http_directory.rs, read whole): the coverage
 * ledger, the place list and the search, the bakery's page
 * with its null-id source, the near and listed-under pages,
 * the retired stub's closed words, and a thread carrying a
 * held comment, a correction, a collapsed comment, a removed
 * comment, and a quarantined one — bodies withheld exactly
 * where the road withholds them.
 */
class DirectoryWireTest {

    private val crestview = "pl:US:FL:Okaloosa:4152311"
    private val okaloosa = "pl:US:FL:Okaloosa"
    private val bakery = "biz:US:FL:1"
    private val diner = "biz:US:FL:3"
    private val office = "biz:US:FL:4"
    private val retired = "biz:US:FL:9"

    private val marksZero =
        """{"rise":0,"sink":0,"witness":0,"protect":0,"flag":0,"dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0}"""

    @Test fun coverageParsesTheLedgerAndTheAboutSentence() {
        val coverage = DirectoryWire.parseCoverage(JSONObject(
            """{"about":"${DirectoryWords.ABOUT}",
              "total_businesses":4,"total_records":5,
              "regions":[{"region":"US-FL","file":"biz-v2026.1-US-FL.mbk-biz.gz",
                "pack_version":"biz-fixture-1","overture_release":"2026-11-18.0",
                "ingested_at":"2026-12-01","count":5}],
              "attribution":"© Overture Maps Foundation, places theme. Data from Meta. Available under CDLA Permissive 2.0."}"""
        ))
        assertEquals(DirectoryWords.ABOUT, coverage.about)
        assertEquals(4, coverage.totalBusinesses)
        assertEquals(5, coverage.totalRecords)
        assertEquals(1, coverage.regions.size)
        assertEquals("US-FL", coverage.regions[0].region)
        assertEquals(5, coverage.regions[0].count)
        assertEquals("2026-11-18.0", coverage.regions[0].overtureRelease)
        assertTrue(coverage.attribution.contains("Overture Maps"))
    }

    @Test fun placeListParsesSummariesAnchorsAndThreadSummaries() {
        val list = DirectoryWire.parseList(JSONObject(
            """{"place":{"id":"$crestview","name":"Crestview"},"count":3,
              "businesses":[
                {"id":"$bakery","name":"Sunrise Bakery","basic_category":"bakery","brand":null,
                 "anchor":{"place_id":"$crestview","method":"name_match","words":"in Crestview","distance_m":0.0},
                 "thread":{"materialized":true,"comment_count":2}},
                {"id":"biz:US:FL:2","name":"Crestview Hardware","basic_category":"hardware_store","brand":null,
                 "anchor":{"place_id":"$crestview","method":"name_match","words":"in Crestview","distance_m":0.0},
                 "thread":{"materialized":false,"comment_count":0}},
                {"id":"$diner","name":"Roadside Diner","basic_category":"restaurant","brand":null,
                 "anchor":{"place_id":"$crestview","method":"nearest","words":"near Crestview","distance_m":1080.0},
                 "thread":{"materialized":false,"comment_count":0}}
              ]}"""
        ))
        assertEquals(crestview, list.placeId)
        assertEquals("Crestview", list.placeName)
        assertEquals(3, list.count)
        assertEquals(3, list.businesses.size)
        assertEquals("Sunrise Bakery", list.businesses[0].name)
        assertTrue(list.businesses[0].thread.materialized)
        assertEquals(2, list.businesses[0].thread.commentCount)
        assertFalse(list.businesses[1].thread.materialized)
        assertEquals("near Crestview · 1,080 m", DirectoryWords.anchorLine(list.businesses[2].anchor))
    }

    @Test fun searchParsesItsQueryAndPlaceScope() {
        val found = DirectoryWire.parseList(JSONObject(
            """{"query":"hardware","place":"$crestview","count":1,
              "businesses":[
                {"id":"biz:US:FL:2","name":"Crestview Hardware","basic_category":"hardware_store","brand":null,
                 "anchor":{"place_id":"$crestview","method":"name_match","words":"in Crestview","distance_m":0.0},
                 "thread":{"materialized":false,"comment_count":0}}
              ]}"""
        ))
        assertEquals("hardware", found.query)
        assertEquals(crestview, found.placeId)
        assertEquals(1, found.count)
        assertEquals("Crestview Hardware", found.businesses[0].name)
    }

    @Test fun bakeryPageParsesFactsSourcesAndTheNullIdSource() {
        val page = DirectoryWire.parsePage(JSONObject(
            """{"business":{"id":"$bakery","gers":"gers-1","name":"Sunrise Bakery",
                "basic_category":"bakery","taxonomy":"Bakery",
                "address":{"freeform":"123 Main St, Crestview, FL 32536","locality":"Crestview","region":"FL","postcode":"32536","country":"US"},
                "lat":30.762,"lon":-86.571,"phones":["+1-850-555-0101"],
                "websites":["https://sunrise.example"],"brand":null,
                "sources":[{"dataset":"meta","id":"m-1","license":"CDLA-Permissive-2.0"},
                           {"dataset":"Overture","id":null,"license":"CDLA-Permissive-2.0"}],
                "confidence":0.9,"operating_status":"operating","retired":false,
                "anchor":{"place_id":"$crestview","method":"name_match","words":"in Crestview","distance_m":0.0,"gazetteer_name":null},
                "refresh":{"pack_version":"biz-fixture-1","region":"US-FL","overture_release":"2026-11-18.0","ingested_at":"2026-12-01"}},
              "corrections_note":"${DirectoryWords.CORRECTIONS_NOTE}",
              "thread":{"materialized":false,"topic_id":null,"comment_count":0,"correction_count":0}}"""
        ))
        assertFalse(page.retired)
        val facts = page.facts!!
        assertEquals("Sunrise Bakery", facts.name)
        assertEquals("bakery", DirectoryWords.categoryWords(facts.basicCategory))
        assertEquals("123 Main St, Crestview, FL 32536", facts.address.freeform)
        assertEquals(listOf("+1-850-555-0101"), facts.phones)
        assertEquals(listOf("https://sunrise.example"), facts.websites)
        assertEquals(2, facts.sources.size)
        assertEquals("CDLA-Permissive-2.0", facts.sources[0].license)
        assertEquals("Overture", facts.sources[1].dataset)
        assertNull("the pack's Overture entry carries a null record id, carried as null", facts.sources[1].id)
        assertEquals("in Crestview", DirectoryWords.anchorLine(facts.anchor))
        assertEquals("2026-11-18.0", facts.refresh.overtureRelease)
        assertEquals(DirectoryWords.CORRECTIONS_NOTE, page.correctionsNote)
        assertFalse(page.thread.materialized)
        assertEquals(0, page.thread.commentCount)
    }

    @Test fun nearPageCarriesItsDistanceAndGazetteerName() {
        val page = DirectoryWire.parsePage(JSONObject(
            """{"business":{"id":"$diner","gers":"gers-3","name":"Roadside Diner",
                "basic_category":"restaurant","taxonomy":null,
                "address":{"freeform":null,"locality":null,"region":null,"postcode":null,"country":null},
                "lat":null,"lon":null,"phones":[],"websites":[],"brand":null,
                "sources":[],"confidence":null,"operating_status":null,"retired":false,
                "anchor":{"place_id":"$crestview","method":"nearest","words":"near Crestview","distance_m":4200.0,"gazetteer_name":"Baker"},
                "refresh":{"pack_version":"biz-fixture-1","region":"US-FL","overture_release":"2026-11-18.0","ingested_at":"2026-12-01"}},
              "corrections_note":"${DirectoryWords.CORRECTIONS_NOTE}",
              "thread":{"materialized":true,"topic_id":"t-9","founded_by":"bob","founded_at_unix":1796000000,"comment_count":1,"correction_count":0}}"""
        ))
        val facts = page.facts!!
        assertEquals("near Crestview · 4,200 m", DirectoryWords.anchorLine(facts.anchor))
        assertEquals("Baker", facts.anchor.gazetteerName)
        assertNull(facts.address.freeform)
        assertTrue(page.thread.materialized)
        assertEquals("bob", page.thread.foundedBy)
    }

    @Test fun listedUnderPageSpeaksTheCountyWords() {
        val page = DirectoryWire.parsePage(JSONObject(
            """{"business":{"id":"$office","gers":"gers-4","name":"County Records Office",
                "basic_category":"government_office","taxonomy":null,
                "address":{"freeform":null,"locality":null,"region":null,"postcode":null,"country":null},
                "lat":null,"lon":null,"phones":[],"websites":[],"brand":null,
                "sources":[],"confidence":null,"operating_status":null,"retired":false,
                "anchor":{"place_id":"$okaloosa","method":"admin","words":"listed under Okaloosa County","distance_m":0.0,"gazetteer_name":null},
                "refresh":{"pack_version":"biz-fixture-1","region":"US-FL","overture_release":"2026-11-18.0","ingested_at":"2026-12-01"}},
              "corrections_note":"${DirectoryWords.CORRECTIONS_NOTE}",
              "thread":{"materialized":false,"topic_id":null,"comment_count":0,"correction_count":0}}"""
        ))
        assertEquals("listed under Okaloosa County", DirectoryWords.anchorLine(page.facts!!.anchor))
        assertEquals("government office", DirectoryWords.categoryWords(page.facts!!.basicCategory))
    }

    @Test fun retiredStubSpeaksItsClosedWordsWithItsThreadIntact() {
        val page = DirectoryWire.parsePage(JSONObject(
            """{"business":{"id":"$retired","retired":true},
              "words":"${DirectoryWords.RETIRED_WORDS}",
              "thread":{"materialized":false,"topic_id":null,"comment_count":0,"correction_count":0}}"""
        ))
        assertTrue(page.retired)
        assertEquals(DirectoryWords.RETIRED_WORDS, page.words)
        assertNull(page.facts)
        assertFalse(page.thread.materialized)
    }

    @Test fun unmaterializedThreadReadsHonestEmpty() {
        val thread = DirectoryWire.parseThread(JSONObject(
            """{"biz_id":"$bakery","materialized":false,"comments":[]}"""
        ))
        assertFalse(thread.materialized)
        assertEquals(0, thread.count)
        assertTrue(thread.comments.isEmpty())
    }

    @Test fun threadParsesHeldCorrectionCollapsedRemovedAndQuarantined() {
        val thread = DirectoryWire.parseThread(JSONObject(
            """{"biz_id":"$bakery","materialized":true,"topic_id":"t-1","count":5,
              "comments":[
                {"post_id":"p-1","comment_no":1,"author":"bob","body":"The morning rolls are worth the drive.",
                 "created_at_unix":1796000000,"held":false,"state":"standing","state_words":"",
                 "collapsed":false,"correction":false,"correction_label":null,"marks":$marksZero},
                {"post_id":"p-2","comment_no":2,"author":"ada","body":"The phone number has changed.",
                 "created_at_unix":1796000060,"held":false,"state":"standing","state_words":"",
                 "collapsed":false,"correction":true,"correction_label":"Correction proposed","marks":$marksZero},
                {"post_id":"p-3","comment_no":3,"author":"ada","body":"My own words, still held.",
                 "created_at_unix":1796000120,"held":true,"state":"held",
                 "state_words":"These words stand held. Only their author reads them here until the Table places them.",
                 "collapsed":false,"correction":false,"correction_label":null,"marks":$marksZero},
                {"post_id":"p-4","comment_no":4,"author":"bob","body":"Words under a pile of sinks.",
                 "created_at_unix":1796000180,"held":false,"state":"collapsed",
                 "state_words":"These words stand collapsed under their marks.",
                 "collapsed":true,"correction":false,"correction_label":null,
                 "marks":{"rise":0,"sink":2,"witness":0,"protect":0,"flag":0,"dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0}},
                {"post_id":"p-5","comment_no":5,"author":"bob","body":null,
                 "created_at_unix":1796000240,"held":false,"state":"removed",
                 "state_words":"This comment was removed by the Table. Its words are kept in the record, not on this page.",
                 "collapsed":false,"correction":false,"correction_label":null,"marks":$marksZero},
                {"post_id":"p-6","comment_no":6,"author":"bob","body":null,
                 "created_at_unix":1796000300,"held":false,"state":"quarantined",
                 "state_words":"These words stand quarantined under the Hunt. Only their hash is kept on the public record while the Table reviews them.",
                 "collapsed":false,"correction":false,"correction_label":null,"marks":$marksZero}
              ]}"""
        ))
        assertTrue(thread.materialized)
        assertEquals(5, thread.count)
        assertEquals(6, thread.comments.size)
        val standing = thread.comments[0]
        assertEquals("standing", standing.state)
        assertEquals("", DirectoryWords.stateLine(standing))
        val correction = thread.comments[1]
        assertTrue(correction.correction)
        assertEquals("Correction proposed", correction.correctionLabel)
        val held = thread.comments[2]
        assertEquals("held", held.state)
        assertTrue(held.held)
        assertEquals("My own words, still held.", held.body)
        assertTrue(DirectoryWords.stateLine(held).startsWith("These words stand held."))
        val collapsed = thread.comments[3]
        assertTrue(collapsed.collapsed)
        assertEquals(2L, collapsed.marks.sink)
        assertEquals("2 sink", DirectoryWords.marksLine(collapsed.marks))
        val removed = thread.comments[4]
        assertEquals("removed", removed.state)
        assertNull("a removed comment's body is withheld by the road", removed.body)
        assertTrue(DirectoryWords.stateLine(removed).startsWith("This comment was removed"))
        val quarantined = thread.comments[5]
        assertEquals("quarantined", quarantined.state)
        assertNull("a quarantined comment's body is withheld by the road", quarantined.body)
    }

    @Test fun spokenCommentAndMarkAnswersParse() {
        val spoken = DirectoryWire.parseSpokenComment(JSONObject(
            """{"biz_id":"$bakery","materialized":true,"topic_id":"t-1",
              "comment":{"post_id":"p-1","comment_no":1,"author":"bob","body":"The morning rolls are worth the drive.",
                "created_at_unix":1796000000,"held":false,"state":"standing","state_words":"",
                "collapsed":false,"correction":false,"correction_label":null,"marks":$marksZero}}"""
        ))
        assertEquals(1L, spoken.commentNo)
        assertEquals("bob", spoken.author)

        val marked = DirectoryWire.parseMarkAnswer(JSONObject(
            """{"biz_id":"$bakery","post_id":"p-1","comment_no":1,"message_id":4611686018427387905,
              "mark":"flag","placed":true,
              "counts":{"rise":0,"sink":0,"witness":0,"protect":0,"flag":1,"dispute":0,"appeal":0,"validate":0,"quarantine":0,"redeem":0},
              "collapsed":false,
              "case":{"id":7,"kind":"business_comment","status":"open"}}"""
        ))
        assertEquals("flag", marked.mark)
        assertTrue(marked.placed)
        assertEquals(1L, marked.counts.flag)
        assertEquals(7L, marked.caseId)
        assertEquals("business_comment", marked.caseKind)
        assertEquals(4611686018427387905L, marked.messageId)
    }

    @Test fun bodiesCarryBodyCorrectionAndMark() {
        val comment = DirectoryWire.buildCommentBody("New phone: 555-0102.", true)
        assertEquals("New phone: 555-0102.", comment.getString("body"))
        assertTrue(comment.getBoolean("correction"))
        val plain = DirectoryWire.buildCommentBody("Good rolls.", false)
        assertFalse(plain.getBoolean("correction"))
        assertEquals("flag", DirectoryWire.buildMarkBody("flag").getString("mark"))
    }

    @Test fun doorLineSpeaksTheTrueCountInPlainWords() {
        assertEquals("2,590 businesses listed here", DirectoryWords.doorLine(2590))
        assertEquals("1 business listed here", DirectoryWords.doorLine(1))
        assertEquals("3 businesses listed here", DirectoryWords.doorLine(3))
        assertEquals("No businesses are listed here yet.", DirectoryWords.doorLine(0))
        assertEquals("No businesses are listed here yet.", DirectoryWords.doorLine(null))
    }

    @Test fun theSentencesAreTheCoresOwn() {
        assertEquals(
            "The business directory is not shelved on this house yet. The businesses are not here to walk.",
            DirectoryWords.NOT_SHELVED_SENTENCE,
        )
        assertEquals(
            "A family member's words stay inside the family. The family version has no business directory.",
            DirectoryWords.FAMILY_SENTENCE,
        )
        assertEquals(
            "This listing has closed or moved in the directory's sources.",
            DirectoryWords.RETIRED_WORDS,
        )
        assertEquals(
            "No one has spoken here yet. The first word opens the thread.",
            DirectoryWords.THREAD_EMPTY,
        )
    }

    @Test fun theDoorNeverStandsInFamilyMode() {
        // The Commons is space 15, absent in the family
        // version: the room that carries this door never
        // stands there, and the guard says the same.
        assertEquals(FamilyMode.State.ABSENT, FamilyMode.state(15))
        assertTrue(DirectoryDoor.stands(isKid = false, familyKnownNotFamily = true))
        assertFalse(DirectoryDoor.stands(isKid = true, familyKnownNotFamily = true))
        assertFalse(DirectoryDoor.stands(isKid = false, familyKnownNotFamily = false))
    }

    @Test fun fakeListsCrestviewAndTheCountySubtree() = runBlocking {
        val fake = FakeDirectoryRepository(me = "ada")
        val crestviewList = fake.businessesInPlace(crestview)
        assertEquals(3, crestviewList.count)
        assertEquals(
            listOf("Crestview Hardware", "Roadside Diner", "Sunrise Bakery"),
            crestviewList.businesses.map { it.name },
        )
        val county = fake.businessesInPlace(okaloosa)
        assertEquals(4, county.count)
        val coverage = fake.coverage()
        assertEquals(4, coverage.totalBusinesses)
        assertEquals(5, coverage.totalRecords)
    }

    @Test fun fakeSearchScopesToThePlace() = runBlocking {
        val fake = FakeDirectoryRepository(me = "ada")
        val found = fake.search("hardware", crestview)
        assertEquals(1, found.count)
        assertEquals("Crestview Hardware", found.businesses[0].name)
        val elsewhere = fake.search("hardware", "pl:US:FL:Okaloosa:4152758")
        assertEquals(0, elsewhere.count)
    }

    @Test fun fakeFirstCommentFoundsTheThreadAndLabelsACorrection() = runBlocking {
        val fake = FakeDirectoryRepository(me = "bob")
        val pageBefore = fake.business(bakery)
        assertFalse(pageBefore.thread.materialized)
        val empty = fake.comments(bakery)
        assertFalse(empty.materialized)
        val first = fake.postComment(bakery, "The morning rolls are worth the drive.")
        assertEquals(1L, first.commentNo)
        val thread = fake.comments(bakery)
        assertTrue(thread.materialized)
        assertEquals(1, thread.count)
        val correction = fake.postComment(bakery, "The phone number has changed.", correction = true)
        assertEquals("Correction proposed", correction.correctionLabel)
        val pageAfter = fake.business(bakery)
        assertEquals(2, pageAfter.thread.commentCount)
        assertEquals(1, pageAfter.thread.correctionCount)
        assertEquals("bob", pageAfter.thread.foundedBy)
    }

    @Test fun fakeFlagStandsAsABusinessCommentCase() = runBlocking {
        val fake = FakeDirectoryRepository(me = "bob")
        val spoken = fake.postComment(bakery, "BUY FOLLOWERS CHEAP CHEAP CHEAP")
        val marked = fake.mark(bakery, spoken.postId, "flag")
        assertTrue(marked.placed)
        assertEquals(1L, marked.counts.flag)
        assertEquals("business_comment", marked.caseKind)
        assertTrue(marked.messageId >= (1L shl 62))
    }

    @Test fun fakePagesByTheBeforeIdiom() = runBlocking {
        val fake = FakeDirectoryRepository(me = "ada")
        val firstPage = fake.businessesInPlace(okaloosa, limit = 2)
        assertEquals(2, firstPage.businesses.size)
        val secondPage = fake.businessesInPlace(
            okaloosa, limit = 2, before = firstPage.businesses.last().id,
        )
        assertEquals(2, secondPage.businesses.size)
        assertTrue(firstPage.businesses.none { it.id in secondPage.businesses.map { b -> b.id } })
    }

    @Test fun fakeRefusesAFamilyMemberOnReadAndWrite() {
        val fake = FakeDirectoryRepository(me = "kiddo", family = true)
        runBlocking {
            try {
                fake.coverage()
                fail("a family member reads nothing in the directory")
            } catch (error: IOException) {
                assertEquals(DirectoryWords.FAMILY_SENTENCE, error.message)
            }
            try {
                fake.postComment(bakery, "I like the bakery.")
                fail("a family member speaks nothing in the directory")
            } catch (error: IOException) {
                assertEquals(DirectoryWords.FAMILY_SENTENCE, error.message)
            }
        }
    }

    @Test fun fakeUnshelvedAnswersWithTheNotShelvedSentence() {
        val fake = FakeDirectoryRepository(me = "ada", shelved = false)
        runBlocking {
            try {
                fake.businessesInPlace(crestview)
                fail("an unshelved directory lists nothing")
            } catch (error: IOException) {
                assertEquals(DirectoryWords.NOT_SHELVED_SENTENCE, error.message)
            }
        }
    }

    @Test fun fakeRetiredPageSpeaksTheClosedWords() = runBlocking {
        val fake = FakeDirectoryRepository(me = "ada")
        val page = fake.business(retired)
        assertTrue(page.retired)
        assertEquals(DirectoryWords.RETIRED_WORDS, page.words)
        assertNull(page.facts)
    }
}
