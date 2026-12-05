package com.macksie.app.contacts

import kotlinx.coroutines.delay
import java.util.UUID

/** The sandbox address book: the whole road walked locally,
 *  under the Core's own rules and its own plain sentences. */
class FakeContactsRepository : ContactsRepository {

    private val contacts = mutableListOf<Contact>()
    private var clock = 1_796_000_000L

    private fun validate(input: ContactInput): ContactInput {
        val name = input.name.trim()
        require(name.isNotEmpty() && name.length <= ContactsWire.NAME_MAX_CHARS) {
            "A contact's name is 1 to ${ContactsWire.NAME_MAX_CHARS} letters."
        }
        require(input.phones.size <= ContactsWire.PHONES_MAX) {
            "A contact carries at most ${ContactsWire.PHONES_MAX} phones."
        }
        require(input.emails.size <= ContactsWire.EMAILS_MAX) {
            "A contact carries at most ${ContactsWire.EMAILS_MAX} emails."
        }
        require(input.emails.all { it.contains('@') }) { "A contact's email must contain @." }
        return ContactInput(
            name = name,
            phones = input.phones.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
            emails = input.emails.map { it.trim() }.filter { it.isNotEmpty() }.distinct(),
            address = input.address?.trim()?.ifEmpty { null },
            note = input.note?.trim()?.ifEmpty { null },
        )
    }

    override suspend fun contacts(): List<Contact> {
        delay(50)
        return contacts.toList()
    }

    override suspend fun create(input: ContactInput): Contact {
        delay(50)
        val clean = validate(input)
        val contact = clean.toContact(UUID.randomUUID().toString(), ++clock, clock)
        contacts += contact
        return contact
    }

    override suspend fun edit(id: String, input: ContactInput): Contact {
        delay(50)
        val index = contacts.indexOfFirst { it.id == id }
        if (index < 0) throw IllegalStateException("No such contact.")
        val clean = validate(input)
        val updated = clean.toContact(id, contacts[index].createdAt, ++clock)
        contacts[index] = updated
        return updated
    }

    override suspend fun remove(id: String) {
        delay(50)
        if (!contacts.removeAll { it.id == id }) throw IllegalStateException("No such contact.")
    }

    override suspend fun importChunk(chunk: List<ContactInput>): Int {
        delay(50)
        require(chunk.size <= ContactsWire.IMPORT_CHUNK) {
            "A batch import carries at most ${ContactsWire.IMPORT_CHUNK} contacts."
        }
        // All-or-nothing, like the Core: validate the whole
        // chunk before anyone is written.
        val cleaned = chunk.map { validate(it) }
        cleaned.forEach { clean ->
            contacts += clean.toContact(UUID.randomUUID().toString(), ++clock, clock)
        }
        return cleaned.size
    }
}
