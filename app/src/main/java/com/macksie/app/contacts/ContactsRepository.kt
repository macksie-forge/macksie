package com.macksie.app.contacts

/**
 * The contacts roads on the home Core. Every road rides the
 * member session and acts only on the caller's own book;
 * another member's id answers the same 404 sentence as an id
 * that does not stand. A refusal arrives in the Core's own
 * plain words and is carried back whole.
 */
interface ContactsRepository {
    suspend fun contacts(): List<Contact>

    suspend fun create(input: ContactInput): Contact

    /** Edit one contact: the whole contact stands in the edit —
     *  the fields the member sees are the fields that change. */
    suspend fun edit(id: String, input: ContactInput): Contact

    suspend fun remove(id: String)

    /** Send ONE import chunk (at most ContactsWire.IMPORT_CHUNK
     *  people — ContactsWire.chunksForImport makes them) and
     *  answer how many the Core took in. */
    suspend fun importChunk(chunk: List<ContactInput>): Int
}
