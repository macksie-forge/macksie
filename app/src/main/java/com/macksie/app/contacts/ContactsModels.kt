package com.macksie.app.contacts

import org.json.JSONArray
import org.json.JSONObject

/**
 * MY CONTACTS — the member's own private address book (run #9,
 * Lane A wave 2: the Android face). The book itself stands in
 * the home Core at /api/v1/contacts; only the owner can see it,
 * and it never enters any search. This file is the pure heart:
 * the wire shapes, the plain words, the on-device search, the
 * phone-book mapping and the import chunking — everything the
 * suites can pin without a phone in hand.
 *
 * Wire shapes (core/src/routes/contacts.rs + contacts.rs):
 *  contact {id, name, phones: [..], emails: [..], address|null,
 *           note|null, created_at, updated_at}
 *  list    {contacts: [contact]}
 *  create  POST /api/v1/contacts            {name, phones,
 *           emails, address, note} -> contact
 *  edit    POST /api/v1/contacts/{id}/edit   (any field; an
 *           explicit null address/note clears it) -> contact
 *  remove  POST /api/v1/contacts/{id}/remove {} -> {removed:true}
 *  import  POST /api/v1/contacts/import {contacts: [input]} ->
 *           {imported, contacts} — at most 500 per call, and one
 *           bad entry refuses the whole batch, so the mapping
 *           below keeps every entry inside the Core's own limits.
 * Times are unix seconds. Parsed null-tolerantly, house style.
 */

data class Contact(
    val id: String,
    val name: String,
    val phones: List<String> = emptyList(),
    val emails: List<String> = emptyList(),
    val address: String? = null,
    val note: String? = null,
    val createdAt: Long = 0L,
    val updatedAt: Long = 0L,
)

/** What the face hands the Core to create or to stand in an
 *  edit: the whole contact, every field. A blank address or
 *  note rides as no address / no note. */
data class ContactInput(
    val name: String,
    val phones: List<String> = emptyList(),
    val emails: List<String> = emptyList(),
    val address: String? = null,
    val note: String? = null,
) {
    fun toContact(id: String, createdAt: Long, updatedAt: Long): Contact = Contact(
        id = id, name = name, phones = phones, emails = emails,
        address = address, note = note, createdAt = createdAt, updatedAt = updatedAt,
    )

    companion object {
        fun of(contact: Contact): ContactInput = ContactInput(
            name = contact.name, phones = contact.phones, emails = contact.emails,
            address = contact.address, note = contact.note,
        )
    }
}

/** Plain words for the face, pinned by the suites. */
object ContactsWords {
    const val TITLE = "MY CONTACTS"
    const val INTRO = "Your address book. Only you can see it."
    const val EMPTY_WORDS = "You have no contacts yet. Add your first one below."
    const val NO_MATCH_WORDS = "No contact matches that name."
    const val IMPORT_BUTTON = "Import from phone book"
    const val IMPORT_INTRO =
        "You can bring your phone's address book into Macksie. Nothing is read until you tap the button and say yes."
    const val PERMISSION_DENIED_WORDS =
        "You said no to reading your phone book, so nothing was imported. Your address book here still works — you can add people by hand."
    const val IMPORT_NONE_WORDS = "Your phone book has no one in it to import."
    const val IMPORT_FAILED_WORDS = "The import did not finish. Nothing was half-done — try again."

    fun countWords(count: Int): String = when (count) {
        0 -> "No contacts."
        1 -> "1 contact."
        else -> "$count contacts."
    }

    /** The plain confirmation the member reads before anything
     *  is sent: how many people stand ready to come in. */
    fun importConfirmWords(count: Int): String =
        "Your phone book has $count ${if (count == 1) "person" else "people"} ready to bring in. Import them into your Macksie address book?"

    fun importedWords(imported: Int): String =
        "Imported $imported ${if (imported == 1) "person" else "people"} from your phone book."
}

/** The form's multi-line fields, pure: phone numbers and email
 *  addresses are written one per line, read back the same way. */
object ContactLines {
    fun entriesToLines(entries: List<String>): String = entries.joinToString("\n")

    fun linesToEntries(text: String): List<String> =
        text.split("\n").map { it.trim() }.filter { it.isNotEmpty() }.distinct()
}

object ContactsWire {

    /** The Core's own batch cap: one import call carries at
     *  most this many contacts (core contacts.rs BATCH_MAX). */
    const val IMPORT_CHUNK = 500

    /** The Core's per-contact limits (contacts.rs): the import
     *  mapping keeps every entry inside them, because one entry
     *  outside them refuses the whole batch. */
    const val NAME_MAX_CHARS = 120
    const val ENTRY_MAX_CHARS = 200
    const val ADDRESS_MAX_CHARS = 500
    const val NOTE_MAX_CHARS = 1000
    const val PHONES_MAX = 10
    const val EMAILS_MAX = 10

    private fun optLong(json: JSONObject, key: String): Long? =
        if (json.isNull(key)) null else json.optLong(key).takeIf { it > 0 }

    private fun optText(json: JSONObject, key: String): String? =
        if (json.isNull(key)) null else json.optString(key).ifBlank { null }

    private fun stringList(json: JSONObject, key: String): List<String> {
        val array = json.optJSONArray(key) ?: return emptyList()
        return (0 until array.length()).map { array.optString(it) }.filter { it.isNotBlank() }
    }

    fun parseContact(json: JSONObject): Contact = Contact(
        id = json.optString("id"),
        name = json.optString("name"),
        phones = stringList(json, "phones"),
        emails = stringList(json, "emails"),
        address = optText(json, "address"),
        note = optText(json, "note"),
        createdAt = optLong(json, "created_at") ?: 0L,
        updatedAt = optLong(json, "updated_at") ?: 0L,
    )

    fun parseContacts(root: JSONObject): List<Contact> {
        val array = root.optJSONArray("contacts") ?: return emptyList()
        return (0 until array.length()).mapNotNull { i ->
            array.optJSONObject(i)?.let { parseContact(it) }
        }.filter { it.id.isNotBlank() }
    }

    /** The import answer's count: the Core's own `imported`,
     *  or the contacts it hands back when the count is absent. */
    fun parseImportedCount(root: JSONObject): Int {
        if (!root.isNull("imported")) return root.optInt("imported")
        val array = root.optJSONArray("contacts")
        return array?.length() ?: 0
    }

    /** One input on the wire: name always; phones and emails as
     *  arrays; address and note as words or an explicit null
     *  (the create road reads null as none; the edit road reads
     *  it as "clear it"). */
    fun buildInputBody(input: ContactInput): JSONObject {
        val body = JSONObject()
        body.put("name", input.name)
        body.put("phones", JSONArray(input.phones))
        body.put("emails", JSONArray(input.emails))
        body.put("address", input.address ?: JSONObject.NULL)
        body.put("note", input.note ?: JSONObject.NULL)
        return body
    }

    /** The import body: {contacts: [input, ...]} — one chunk,
     *  never more than IMPORT_CHUNK entries. */
    fun buildImportBody(chunk: List<ContactInput>): JSONObject {
        val array = JSONArray()
        chunk.forEach { array.put(buildInputBody(it)) }
        return JSONObject().put("contacts", array)
    }

    /** The on-device search: my contacts whose NAME carries the
     *  words, in the book's own order. A blank search stands the
     *  whole book. */
    fun filterByName(contacts: List<Contact>, query: String): List<Contact> {
        val needle = query.trim().lowercase()
        if (needle.isEmpty()) return contacts
        return contacts.filter { it.name.lowercase().contains(needle) }
    }

    /** Split an import into calls the Core accepts: chunks of
     *  at most IMPORT_CHUNK, in order. An empty book makes no
     *  chunks and no calls. */
    fun chunksForImport(inputs: List<ContactInput>): List<List<ContactInput>> =
        inputs.chunked(IMPORT_CHUNK)
}

/** One person as the phone book hands them over, before any
 *  Macksie shaping: raw fields, any of them empty. This is the
 *  shape the thin platform adapter (PhoneBookReader) fills. */
data class DeviceContact(
    val name: String,
    val phones: List<String> = emptyList(),
    val emails: List<String> = emptyList(),
    val address: String? = null,
    val note: String? = null,
)

/**
 * The phone-book mapping, pure: a device contact becomes a wire
 * contact the Core will accept, or nothing at all.
 *
 * A person with no name cannot stand in the book (the Core asks
 * a name of every contact), so they map to null and are left
 * out — never sent to fail the whole batch. Every other field
 * is trimmed, emptied entries fall away, duplicates collapse,
 * the lists are capped at the Core's own counts, and anything
 * longer than the Core's own limits is cut to fit rather than
 * refused.
 */
object PhoneBookMapping {

    fun toWire(device: DeviceContact): ContactInput? {
        val name = device.name.trim().take(ContactsWire.NAME_MAX_CHARS)
        if (name.isEmpty()) return null
        return ContactInput(
            name = name,
            phones = cleanEntries(device.phones, ContactsWire.PHONES_MAX),
            emails = cleanEntries(device.emails, ContactsWire.EMAILS_MAX)
                // The Core asks an @ of every email; a phone-book
                // entry without one is left out, not sent to fail.
                .filter { it.contains('@') },
            address = cleanText(device.address, ContactsWire.ADDRESS_MAX_CHARS),
            note = cleanText(device.note, ContactsWire.NOTE_MAX_CHARS),
        )
    }

    /** The whole phone book, mapped: the people who can stand,
     *  in the phone book's own order. */
    fun toWireAll(deviceContacts: List<DeviceContact>): List<ContactInput> =
        deviceContacts.mapNotNull { toWire(it) }

    private fun cleanEntries(entries: List<String>, max: Int): List<String> =
        entries.map { it.trim() }
            .filter { it.isNotEmpty() && it.length <= ContactsWire.ENTRY_MAX_CHARS }
            .distinct()
            .take(max)

    private fun cleanText(text: String?, max: Int): String? =
        text?.trim()?.take(max)?.ifEmpty { null }
}

/** What the import does next, decided in plain logic so the
 *  suites can walk every road — including the denied one —
 *  without a phone or a permission dialog. */
sealed interface ImportOutcome {
    /** The member said no (or the phone said no for them):
     *  nothing was read, nothing was sent, and the manual book
     *  stands untouched. Carries the plain words to show. */
    data class Denied(val words: String) : ImportOutcome

    /** Permission stood, but no one in the phone book can
     *  stand in this book. */
    data class NothingToImport(val words: String) : ImportOutcome

    /** People stand ready: the member confirms, then these
     *  chunks go up one call at a time. */
    data class Ready(val people: List<ContactInput>, val chunks: List<List<ContactInput>>) : ImportOutcome {
        val count: Int get() = people.size
        val confirmWords: String get() = ContactsWords.importConfirmWords(count)
    }
}

object ContactsImportLogic {

    /**
     * Decide the import from the two facts the face can know:
     * whether the READ_CONTACTS permission stands, and — only
     * when it stands — what the phone book held. The denied
     * road never touches the book at all.
     */
    fun plan(permissionGranted: Boolean, deviceContacts: List<DeviceContact>): ImportOutcome {
        if (!permissionGranted) return ImportOutcome.Denied(ContactsWords.PERMISSION_DENIED_WORDS)
        val people = PhoneBookMapping.toWireAll(deviceContacts)
        if (people.isEmpty()) return ImportOutcome.NothingToImport(ContactsWords.IMPORT_NONE_WORDS)
        return ImportOutcome.Ready(people, ContactsWire.chunksForImport(people))
    }
}
