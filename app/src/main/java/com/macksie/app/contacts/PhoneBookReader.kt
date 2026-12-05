package com.macksie.app.contacts

import android.content.Context
import android.provider.ContactsContract

/**
 * The phone book's edge: the thinnest possible platform adapter.
 * Everything decidable — the mapping, the chunking, the denied
 * road — lives in ContactsModels where the suites can pin it;
 * all that stands here is the one walk over Android's contacts
 * store that only a phone can do. The caller holds the
 * READ_CONTACTS permission before reading; this reader never
 * asks for it and never reads on its own.
 */
interface PhoneBookSource {
    /** The phone book's people, raw, in the store's own order. */
    fun read(): List<DeviceContact>
}

/** The device contacts store, read through one Data-table walk:
 *  a person's name, phone numbers, email addresses, postal
 *  address and note, grouped by their contact id. */
class AndroidPhoneBookSource(private val context: Context) : PhoneBookSource {

    override fun read(): List<DeviceContact> {
        val resolver = context.contentResolver
        val people = LinkedHashMap<Long, MutableDeviceContact>()
        val projection = arrayOf(
            ContactsContract.Data.CONTACT_ID,
            ContactsContract.Data.DISPLAY_NAME,
            ContactsContract.Data.MIMETYPE,
            ContactsContract.Data.DATA1,
        )
        resolver.query(
            ContactsContract.Data.CONTENT_URI,
            projection,
            null,
            null,
            ContactsContract.Data.CONTACT_ID,
        )?.use { cursor ->
            val idAt = cursor.getColumnIndex(ContactsContract.Data.CONTACT_ID)
            val nameAt = cursor.getColumnIndex(ContactsContract.Data.DISPLAY_NAME)
            val mimeAt = cursor.getColumnIndex(ContactsContract.Data.MIMETYPE)
            val dataAt = cursor.getColumnIndex(ContactsContract.Data.DATA1)
            while (cursor.moveToNext()) {
                val id = cursor.getLong(idAt)
                val person = people.getOrPut(id) {
                    MutableDeviceContact(cursor.getString(nameAt)?.trim().orEmpty())
                }
                val value = cursor.getString(dataAt)?.trim().orEmpty()
                if (value.isEmpty()) continue
                when (cursor.getString(mimeAt)) {
                    ContactsContract.CommonDataKinds.Phone.CONTENT_ITEM_TYPE ->
                        person.phones += value
                    ContactsContract.CommonDataKinds.Email.CONTENT_ITEM_TYPE ->
                        person.emails += value
                    ContactsContract.CommonDataKinds.StructuredPostal.CONTENT_ITEM_TYPE ->
                        if (person.address == null) person.address = value
                    ContactsContract.CommonDataKinds.Note.CONTENT_ITEM_TYPE ->
                        if (person.note == null) person.note = value
                }
            }
        }
        return people.values.map { it.frozen() }
    }

    private class MutableDeviceContact(val name: String) {
        val phones = mutableListOf<String>()
        val emails = mutableListOf<String>()
        var address: String? = null
        var note: String? = null

        fun frozen(): DeviceContact = DeviceContact(
            name = name,
            phones = phones.toList(),
            emails = emails.toList(),
            address = address,
            note = note,
        )
    }
}
