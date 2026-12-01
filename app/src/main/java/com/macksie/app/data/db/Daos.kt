package com.macksie.app.data.db

import androidx.room.Dao
import androidx.room.Insert
import androidx.room.OnConflictStrategy
import androidx.room.Query
import kotlinx.coroutines.flow.Flow

@Dao
interface ContactDao {

    @Query("SELECT * FROM contacts ORDER BY displayName ASC")
    fun observeAll(): Flow<List<ContactEntity>>

    @Query("SELECT * FROM contacts WHERE accountName = :accountName")
    suspend fun find(accountName: String): ContactEntity?

    @Insert(onConflict = OnConflictStrategy.REPLACE)
    suspend fun upsert(contact: ContactEntity)

    @Query("DELETE FROM contacts WHERE accountName = :accountName")
    suspend fun delete(accountName: String)
}

@Dao
interface MessageDao {

    @Query("SELECT * FROM messages WHERE contactAccount = :contactAccount ORDER BY sentAtMillis ASC, id ASC")
    fun observeThread(contactAccount: String): Flow<List<MessageEntity>>

    @Query("SELECT * FROM messages WHERE contactAccount = :contactAccount ORDER BY sentAtMillis DESC, id DESC LIMIT 1")
    suspend fun latest(contactAccount: String): MessageEntity?

    @Insert
    suspend fun insert(message: MessageEntity): Long

    @Query("UPDATE messages SET state = :state WHERE id = :id")
    suspend fun setState(id: Long, state: String)

    @Query("UPDATE messages SET remoteId = :remoteId, state = :state WHERE id = :id")
    suspend fun markSent(id: Long, remoteId: String, state: String)

    @Query("SELECT * FROM messages WHERE remoteId = :remoteId LIMIT 1")
    suspend fun findByRemoteId(remoteId: String): MessageEntity?

    @Query("UPDATE messages SET mediaLocalPath = :path WHERE id = :id")
    suspend fun setMediaLocalPath(id: Long, path: String)

    /** Queued outgoing words and notes for one thread, oldest
     *  first — the flush's work list (item (c) §1c). */
    @Query(
        "SELECT * FROM messages WHERE contactAccount = :contactAccount " +
            "AND outgoing = 1 AND state = 'QUEUED' ORDER BY id ASC"
    )
    suspend fun queuedOutgoing(contactAccount: String): List<MessageEntity>

    /** A flushed voice note takes its Core media id with its sent mark. */
    @Query("UPDATE messages SET remoteId = :remoteId, state = :state, mediaId = :mediaId, mediaSizeBytes = :sizeBytes WHERE id = :id")
    suspend fun markVoiceSent(id: Long, remoteId: String, state: String, mediaId: String, sizeBytes: Long)

    /** The newest server id held for a thread — the poll cursor. */
    @Query(
        "SELECT remoteId FROM messages WHERE contactAccount = :contactAccount " +
            "AND remoteId IS NOT NULL ORDER BY CAST(remoteId AS INTEGER) DESC LIMIT 1"
    )
    suspend fun latestRemoteId(contactAccount: String): String?
}
