package com.macksie.app.contacts

import kotlinx.coroutines.runBlocking
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/**
 * MY CONTACTS (run #9, Lane A wave 2): the wire shapes against
 * the Core's contacts roads, the on-device name search, the
 * phone-book mapping, the import chunking, and the
 * permission-denied road — all walked at the logic level with
 * plainly fake people.
 */
class ContactsWireTest {

    private val adaJson =
        """{"id":"c-1","name":"Ada Fixture","phones":["555-0100","555-0101"],"emails":["ada@example.com"],"address":"1 Fixture Lane","note":"A made-up person","created_at":1796000000,"updated_at":1796000500}"""
    private val bobJson =
        """{"id":"c-2","name":"Bob Fixture","phones":[],"emails":[],"address":null,"note":null,"created_at":1796000100,"updated_at":1796000100}"""

    @Test fun contactParses() {
        val contact = ContactsWire.parseContact(JSONObject(adaJson))
        assertEquals("c-1", contact.id)
        assertEquals("Ada Fixture", contact.name)
        assertEquals(listOf("555-0100", "555-0101"), contact.phones)
        assertEquals(listOf("ada@example.com"), contact.emails)
        assertEquals("1 Fixture Lane", contact.address)
        assertEquals("A made-up person", contact.note)
        assertEquals(1796000000L, contact.createdAt)
        assertEquals(1796000500L, contact.updatedAt)
    }

    @Test fun contactParsesNullsAsStandingNothing() {
        val contact = ContactsWire.parseContact(JSONObject(bobJson))
        assertEquals("Bob Fixture", contact.name)
        assertTrue(contact.phones.isEmpty())
        assertNull(contact.address)
        assertNull(contact.note)
    }

    @Test fun listParsesAndDropsIdlessRows() {
        val contacts = ContactsWire.parseContacts(
            JSONObject("""{"contacts":[$adaJson,$bobJson,{"name":"No Id Fixture"}]}"""),
        )
        assertEquals(2, contacts.size)
        assertEquals("Ada Fixture", contacts[0].name)
        assertTrue(ContactsWire.parseContacts(JSONObject("{}")).isEmpty())
    }

    @Test fun inputBodyCarriesEveryFieldAndNullsForNone() {
        val body = ContactsWire.buildInputBody(
            ContactInput(
                name = "Ada Fixture",
                phones = listOf("555-0100"),
                emails = listOf("ada@example.com"),
                address = "1 Fixture Lane",
                note = null,
            ),
        )
        assertEquals("Ada Fixture", body.getString("name"))
        assertEquals("555-0100", body.getJSONArray("phones").getString(0))
        assertEquals("ada@example.com", body.getJSONArray("emails").getString(0))
        assertEquals("1 Fixture Lane", body.getString("address"))
        assertTrue(body.isNull("note"))
    }

    @Test fun importBodyWrapsTheChunk() {
        val body = ContactsWire.buildImportBody(
            listOf(ContactInput("Ada Fixture"), ContactInput("Bob Fixture")),
        )
        assertEquals(2, body.getJSONArray("contacts").length())
        assertEquals("Bob Fixture", body.getJSONArray("contacts").getJSONObject(1).getString("name"))
    }

    @Test fun importedCountReadsTheCoresCountOrItsContacts() {
        assertEquals(3, ContactsWire.parseImportedCount(JSONObject("""{"imported":3,"contacts":[]}""")))
        assertEquals(2, ContactsWire.parseImportedCount(JSONObject("""{"contacts":[{},{}]}""")))
        assertEquals(0, ContactsWire.parseImportedCount(JSONObject("{}")))
    }

    @Test fun searchFiltersByNameOnlyOnDevice() {
        val book = ContactsWire.parseContacts(JSONObject("""{"contacts":[$adaJson,$bobJson]}"""))
        assertEquals(2, ContactsWire.filterByName(book, "").size)
        assertEquals(2, ContactsWire.filterByName(book, "  ").size)
        assertEquals(listOf("Ada Fixture"), ContactsWire.filterByName(book, "ada").map { it.name })
        assertEquals(listOf("Bob Fixture"), ContactsWire.filterByName(book, "BOB").map { it.name })
        assertTrue("the search reads names, not numbers", ContactsWire.filterByName(book, "555-0100").isEmpty())
        assertTrue(ContactsWire.filterByName(book, "Nobody").isEmpty())
    }

    @Test fun formLinesRoundTrip() {
        assertEquals("555-0100\n555-0101", ContactLines.entriesToLines(listOf("555-0100", "555-0101")))
        assertEquals(
            listOf("555-0100", "555-0101"),
            ContactLines.linesToEntries(" 555-0100 \n\n555-0101\n555-0100"),
        )
        assertTrue(ContactLines.linesToEntries("").isEmpty())
    }

    /* ---------------- the phone-book mapping ---------------- */

    @Test fun mappingShapesADeviceContactForTheWire() {
        val wire = PhoneBookMapping.toWire(
            DeviceContact(
                name = "  Ada Fixture  ",
                phones = listOf(" 555-0100 ", "", "555-0100", "555-0101"),
                emails = listOf("ada@example.com", "not-an-email"),
                address = " 1 Fixture Lane ",
                note = " A made-up person ",
            ),
        )
        assertEquals("Ada Fixture", wire?.name)
        assertEquals(listOf("555-0100", "555-0101"), wire?.phones)
        assertEquals(listOf("ada@example.com"), wire?.emails)
        assertEquals("1 Fixture Lane", wire?.address)
        assertEquals("A made-up person", wire?.note)
    }

    @Test fun mappingLeavesOutTheNameless() {
        assertNull(PhoneBookMapping.toWire(DeviceContact(name = "   ", phones = listOf("555-0100"))))
        val all = PhoneBookMapping.toWireAll(
            listOf(DeviceContact(""), DeviceContact("Bob Fixture"), DeviceContact("  ")),
        )
        assertEquals(listOf("Bob Fixture"), all.map { it.name })
    }

    @Test fun mappingKeepsEveryEntryInsideTheCoresLimits() {
        val longName = "N".repeat(ContactsWire.NAME_MAX_CHARS + 40)
        val manyPhones = (1..ContactsWire.PHONES_MAX + 5).map { "555-01%02d".format(it) }
        val wire = PhoneBookMapping.toWire(
            DeviceContact(
                name = longName,
                phones = manyPhones + listOf("x".repeat(ContactsWire.ENTRY_MAX_CHARS + 1)),
                emails = (1..ContactsWire.EMAILS_MAX + 3).map { "fake$it@example.com" },
                address = "A".repeat(ContactsWire.ADDRESS_MAX_CHARS + 100),
                note = "n".repeat(ContactsWire.NOTE_MAX_CHARS + 100),
            ),
        )!!
        assertEquals(ContactsWire.NAME_MAX_CHARS, wire.name.length)
        assertEquals(ContactsWire.PHONES_MAX, wire.phones.size)
        assertTrue(wire.phones.all { it.length <= ContactsWire.ENTRY_MAX_CHARS })
        assertEquals(ContactsWire.EMAILS_MAX, wire.emails.size)
        assertEquals(ContactsWire.ADDRESS_MAX_CHARS, wire.address?.length)
        assertEquals(ContactsWire.NOTE_MAX_CHARS, wire.note?.length)
    }

    /* ---------------- chunking + the import plan ---------------- */

    @Test fun chunkingNeverExceedsTheCoresCap() {
        assertTrue(ContactsWire.chunksForImport(emptyList()).isEmpty())
        assertEquals(listOf(1), ContactsWire.chunksForImport(listOf(ContactInput("A Fixture"))).map { it.size })
        val cap = ContactsWire.IMPORT_CHUNK
        assertEquals(listOf(cap), ContactsWire.chunksForImport((1..cap).map { ContactInput("P$it") }).map { it.size })
        assertEquals(
            listOf(cap, 1),
            ContactsWire.chunksForImport((1..cap + 1).map { ContactInput("P$it") }).map { it.size },
        )
        assertEquals(
            listOf(cap, cap, 200),
            ContactsWire.chunksForImport((1..2 * cap + 200).map { ContactInput("P$it") }).map { it.size },
        )
    }

    @Test fun deniedPlanNeverTouchesTheBook() {
        val outcome = ContactsImportLogic.plan(
            permissionGranted = false,
            deviceContacts = listOf(DeviceContact("Ada Fixture")),
        )
        assertTrue(outcome is ImportOutcome.Denied)
        assertEquals(ContactsWords.PERMISSION_DENIED_WORDS, (outcome as ImportOutcome.Denied).words)
        assertTrue(ContactsWords.PERMISSION_DENIED_WORDS.contains("add people by hand"))
    }

    @Test fun grantedPlanOnAnEmptyBookImportsNothing() {
        val outcome = ContactsImportLogic.plan(true, listOf(DeviceContact(""), DeviceContact("  ")))
        assertTrue(outcome is ImportOutcome.NothingToImport)
    }

    @Test fun grantedPlanStandsPeopleReadyWithAPlainCount() {
        val outcome = ContactsImportLogic.plan(
            true,
            listOf(
                DeviceContact("Ada Fixture", phones = listOf("555-0100")),
                DeviceContact("Bob Fixture"),
            ),
        )
        assertTrue(outcome is ImportOutcome.Ready)
        val ready = outcome as ImportOutcome.Ready
        assertEquals(2, ready.count)
        assertEquals(1, ready.chunks.size)
        assertTrue(ready.confirmWords.contains("2 people"))
    }

    /* ---------------- the fake book walks the whole road ---------------- */

    @Test fun fakeBookCreatesEditsRemovesAndImports() = runBlocking {
        val fake = FakeContactsRepository()
        val ada = fake.create(
            ContactInput(
                name = "Ada Fixture",
                phones = listOf("555-0100"),
                emails = listOf("ada@example.com"),
            ),
        )
        assertEquals(1, fake.contacts().size)
        val edited = fake.edit(ada.id, ContactInput(name = "Ada Fixture-Lovelace", address = "1 Fixture Lane"))
        assertEquals("Ada Fixture-Lovelace", edited.name)
        assertEquals(ada.id, edited.id)
        assertEquals(ada.createdAt, edited.createdAt)

        val taken = fake.importChunk(listOf(ContactInput("Bob Fixture"), ContactInput("Cyd Fixture")))
        assertEquals(2, taken)
        assertEquals(3, fake.contacts().size)

        fake.remove(ada.id)
        assertEquals(listOf("Bob Fixture", "Cyd Fixture"), fake.contacts().map { it.name })

        val refused = runCatching {
            fake.importChunk(listOf(ContactInput("Good Fixture"), ContactInput("  ")))
        }
        assertTrue(refused.isFailure)
        assertEquals("a refused chunk writes nothing", 2, fake.contacts().size)
    }
}
