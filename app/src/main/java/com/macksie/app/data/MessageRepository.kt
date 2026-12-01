package com.macksie.app.data

import com.macksie.app.data.db.ContactDao
import com.macksie.app.data.db.ContactEntity
import com.macksie.app.data.db.MessageDao
import com.macksie.app.data.db.MessageEntity
import java.io.File
import kotlinx.coroutines.flow.Flow

/**
 * The local conversation record. Transport (WebSocket relay, wake channels)
 * plugs in behind this interface later; the UI only ever talks to the
 * on-device store, which is the point of the design.
 */
interface MessageRepository {
    fun observeContacts(): Flow<List<ContactEntity>>
    fun observeThread(contactAccount: String): Flow<List<MessageEntity>>
    suspend fun ensureContact(accountName: String, displayName: String, email: String? = null)
    /**
     * Send words. [vanishAfterSeconds] lights a fuse
     * (EXPANSION.md §1: an hour, a day, or a week); null — the
     * ordinary send — means the words stay.
     */
    suspend fun send(contactAccount: String, body: String, vanishAfterSeconds: Long? = null): Long
    suspend fun receive(contactAccount: String, body: String, sentAtMillis: Long): Long

    /**
     * Send a voice note: a recording the member just spoke into
     * [audioFile], in the shape [mime]. The words are empty; the
     * recording is the message.
     */
    suspend fun sendVoice(contactAccount: String, audioFile: File, mime: String): Long

    /** The playable file for a voice note's recording, when it rests on this phone. */
    suspend fun mediaFile(message: MessageEntity): File?
}

class RoomMessageRepository(
    private val messageDao: MessageDao,
    private val contactDao: ContactDao,
) : MessageRepository {

    override fun observeContacts(): Flow<List<ContactEntity>> = contactDao.observeAll()

    override fun observeThread(contactAccount: String): Flow<List<MessageEntity>> =
        messageDao.observeThread(contactAccount)

    override suspend fun ensureContact(accountName: String, displayName: String, email: String?) {
        if (contactDao.find(accountName) == null) {
            contactDao.upsert(
                ContactEntity(
                    accountName = accountName,
                    displayName = displayName,
                    email = email,
                    createdAtMillis = System.currentTimeMillis(),
                )
            )
        }
    }

    override suspend fun send(
        contactAccount: String,
        body: String,
        vanishAfterSeconds: Long?,
    ): Long =
        messageDao.insert(
            MessageEntity(
                contactAccount = contactAccount,
                outgoing = true,
                body = body,
                sentAtMillis = System.currentTimeMillis(),
                state = MessageEntity.STATE_QUEUED,
                vanishAfterSeconds = vanishAfterSeconds,
                vanishesAtMillis = vanishAfterSeconds?.let {
                    System.currentTimeMillis() + it * 1000
                },
            )
        )

    override suspend fun receive(contactAccount: String, body: String, sentAtMillis: Long): Long =
        messageDao.insert(
            MessageEntity(
                contactAccount = contactAccount,
                outgoing = false,
                body = body,
                sentAtMillis = sentAtMillis,
                state = MessageEntity.STATE_DELIVERED,
            )
        )

    override suspend fun sendVoice(contactAccount: String, audioFile: File, mime: String): Long =
        messageDao.insert(
            MessageEntity(
                contactAccount = contactAccount,
                outgoing = true,
                body = "",
                sentAtMillis = System.currentTimeMillis(),
                state = MessageEntity.STATE_QUEUED,
                mediaMime = mime,
                mediaSizeBytes = audioFile.length(),
                mediaLocalPath = audioFile.absolutePath,
            )
        )

    override suspend fun mediaFile(message: MessageEntity): File? =
        message.mediaLocalPath?.let { File(it) }?.takeIf { it.exists() }
}
