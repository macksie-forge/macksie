package com.macksie.app.library

import com.macksie.app.familymode.FamilyMode
import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Assert.fail
import org.junit.Test

/**
 * The Plaza wall wire contract (space 12): the shapes the
 * faces parse, taken from the Core's own roads and its
 * http_library_plaza.rs fixtures — the wall entry the owner
 * knight published, the {path} bodies, the {unpublished}
 * answer, and the Core's refusal sentences pinned WHOLE,
 * exactly as the desktop pinned them.
 */
class PlazaWireTest {

    private val wallJson = JSONObject(
        """{"total":1,"items":[
           {"id":"lab-wall-1","path":"harbor.jpg","name":"harbor.jpg",
            "size":43,"published_at":1700000000,"by":"knight"}]}""",
    )

    @Test
    fun wallParsesTheCoresShape() {
        val wall = PlazaWire.parseWall(wallJson)
        assertEquals(1, wall.total)
        assertEquals(1, wall.items.size)
        val entry = wall.items[0]
        assertEquals("lab-wall-1", entry.id)
        assertEquals("harbor.jpg", entry.path)
        assertEquals("harbor.jpg", entry.name)
        assertEquals(43L, entry.size)
        assertEquals(1_700_000_000L, entry.publishedAt)
        assertEquals("knight", entry.by)
    }

    @Test
    fun emptyWallParsesHonestly() {
        val wall = PlazaWire.parseWall(JSONObject("""{"items":[],"total":0}"""))
        assertEquals(0, wall.total)
        assertTrue(wall.items.isEmpty())
        assertEquals(
            "No pictures on the Plaza yet. Pictures the owner puts up from Photos will stand here.",
            PlazaWords.EMPTY_WORDS,
        )
    }

    @Test
    fun publishAndUnpublishBodiesCarryThePathAlone() {
        assertEquals("harbor.jpg", PlazaWire.buildPathBody("harbor.jpg").getString("path"))
        assertEquals(1, PlazaWire.buildPathBody("harbor.jpg").length())
        assertEquals("a/b.png", PlazaWire.buildPathBody("a/b.png").getString("path"))
    }

    @Test
    fun publishAnswerIsTheEntryItself() {
        val entry = PlazaWire.parsePublishAnswer(
            JSONObject(
                """{"id":"lab-wall-1","path":"harbor.jpg","name":"harbor.jpg",
                    "size":43,"published_at":1700000000,"by":"knight"}""",
            ),
        )
        assertEquals("lab-wall-1", entry.id)
        assertEquals("knight", entry.by)
    }

    @Test
    fun unpublishAnswerUnwrapsTheEntry() {
        val entry = PlazaWire.parseUnpublishAnswer(
            JSONObject(
                """{"unpublished":{"id":"lab-wall-1","path":"harbor.jpg","name":"harbor.jpg",
                    "size":43,"published_at":1700000000,"by":"knight"}}""",
            ),
        )
        assertEquals("harbor.jpg", entry.path)
        assertEquals("lab-wall-1", entry.id)
    }

    @Test
    fun plazaBytesPathCarriesTheWallId() {
        assertEquals("/api/v1/library/plaza/bytes?id=lab-wall-1", PlazaWire.plazaBytesPath("lab-wall-1"))
        assertTrue(PlazaWire.plazaBytesPath("a b").contains("id=a+b"))
    }

    @Test
    fun refusalSentencesArePinnedWhole() {
        assertEquals(
            "A family member cannot put a picture on the Plaza wall. The family version has no Plaza wall.",
            PlazaWords.FAMILY_WORDS,
        )
        assertEquals(
            "Only the owner of this house can put a picture on the Plaza wall.",
            PlazaWords.OWNER_WORDS,
        )
        assertEquals(
            "That kind of picture cannot be made safe for the Plaza wall. Only a JPEG or PNG can go up, with its location and camera notes stripped away.",
            PlazaWords.UNSTRIPPABLE_WORDS,
        )
        assertEquals("That picture is not on the Plaza wall.", PlazaWords.NOT_PUBLISHED_WORDS)
    }

    @Test
    fun unstrippableKindsAreKnownFromTheEnding() {
        assertEquals(PlazaWords.UNSTRIPPABLE_WORDS, PlazaWords.unstrippableWords("phone.heic"))
        assertEquals(PlazaWords.UNSTRIPPABLE_WORDS, PlazaWords.unstrippableWords("phone.HEIF"))
        assertEquals(PlazaWords.UNSTRIPPABLE_WORDS, PlazaWords.unstrippableWords("clip.webp"))
        assertEquals(PlazaWords.UNSTRIPPABLE_WORDS, PlazaWords.unstrippableWords("dance.gif"))
        assertNull(PlazaWords.unstrippableWords("harbor.jpg"))
        assertNull(PlazaWords.unstrippableWords("harbor.jpeg"))
        assertNull(PlazaWords.unstrippableWords("harbor.png"))
    }

    @Test
    fun publishedStandingComesFromTheWall() {
        val wall = PlazaWire.parseWall(wallJson)
        assertEquals("lab-wall-1", wall.entryForPath("harbor.jpg")?.id)
        assertNull(wall.entryForPath("other.jpg"))
        assertEquals("On your Plaza", PlazaWords.PUBLISHED_BADGE)
        assertEquals("Put this picture on your Plaza", PlazaWords.PUT_WORDS)
        assertEquals("Take it off your Plaza", PlazaWords.TAKE_WORDS)
    }

    @Test
    fun introCarriesBothReachFacts() {
        assertTrue(PlazaWords.INTRO.contains("inside this house's Macksie world"))
        assertTrue(PlazaWords.INTRO.contains("the node's members can see these pictures here"))
        assertTrue(PlazaWords.INTRO.contains("they are not on the open internet"))
    }

    @Test
    fun entryLineNamesSizeAndWhoPutItUp() {
        val line = PlazaWords.entryLine(PlazaWire.parseWall(wallJson).items[0])
        assertTrue(line.contains("harbor.jpg"))
        assertTrue(line.contains("put up by knight"))
    }

    @Test
    fun fakePublishesListsServesStrippedBytesAndUnpublishes() = runBlocking {
        val fake = FakePlazaRepository()
        assertTrue(fake.plazaWall().items.isEmpty())
        val entry = fake.publish("harbor.jpg")
        assertEquals("knight", entry.by)
        val wall = fake.plazaWall()
        assertEquals(1, wall.total)
        assertEquals(entry, wall.entryForPath("harbor.jpg"))
        val bytes = fake.plazaBytes(entry.id)
        assertFalse(String(bytes, Charsets.ISO_8859_1).contains("Exif"))
        assertFalse(String(bytes, Charsets.ISO_8859_1).contains("GPSDATA"))
        fake.unpublish("harbor.jpg")
        assertTrue(fake.plazaWall().items.isEmpty())
    }

    @Test
    fun fakeRefusesFamilyNonOwnerAndUnstrippableWhole() = runBlocking {
        suspend fun refusal(acts: PlazaActs, path: String): String {
            try {
                acts.publish(path)
                fail("publish should have refused")
            } catch (e: LibraryRepository.LibraryFailure) {
                return e.message ?: ""
            }
            return ""
        }
        assertEquals(PlazaWords.FAMILY_WORDS, refusal(FakePlazaRepository(family = true), "harbor.jpg"))
        assertEquals(
            PlazaWords.OWNER_WORDS,
            refusal(FakePlazaRepository(member = "dame", owner = "knight"), "harbor.jpg"),
        )
        assertEquals(PlazaWords.UNSTRIPPABLE_WORDS, refusal(FakePlazaRepository(), "phone.heic"))
        Unit
    }

    @Test
    fun familyBranchOfSpace12StandsExactlyAsItWas() {
        // The kid branch of space 12 is the Charter door — the
        // one written stone — and this lane does not touch it:
        // space 12 stands PRESENT (never ABSENT, never
        // TRANSFORMED) with its plain note whole.
        assertEquals(FamilyMode.State.PRESENT, FamilyMode.state(12))
        assertFalse(12 in FamilyMode.ABSENT)
        assertFalse(12 in FamilyMode.TRANSFORMED)
        assertEquals("The one written stone of the kingdom.", FamilyMode.PLAIN_NOTES[12])
    }
}
