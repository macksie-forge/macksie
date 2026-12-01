package com.macksie.app.data.db

import androidx.room.Entity
import androidx.room.ForeignKey
import androidx.room.Index
import androidx.room.PrimaryKey

/**
 * Device-side message store (founder's ruling: messages live on the phone /
 * desktop app, not the server). The server is a rendezvous and a
 * store-and-forward relay; the record of the conversation is here,
 * encrypted at rest by SQLCipher.
 */

@Entity(tableName = "contacts")
data class ContactEntity(
    /** The member's account name, e.g. "knight" / "dame". Primary key by design. */
    @PrimaryKey val accountName: String,
    val displayName: String,
    /** e.g. "dame@macksie.com" once mail stands up. */
    val email: String? = null,
    /** Base64 public key of the contact's device, once exchanged. */
    val devicePublicKey: String? = null,
    val createdAtMillis: Long,
)

@Entity(
    tableName = "messages",
    foreignKeys = [
        ForeignKey(
            entity = ContactEntity::class,
            parentColumns = ["accountName"],
            childColumns = ["contactAccount"],
            onDelete = ForeignKey.CASCADE,
        )
    ],
    indices = [Index("contactAccount"), Index("sentAtMillis")],
)
data class MessageEntity(
    @PrimaryKey(autoGenerate = true) val id: Long = 0,
    /** Conversation partner (the contact this thread belongs to). */
    val contactAccount: String,
    /** True if the local account sent it. */
    val outgoing: Boolean,
    val body: String,
    val sentAtMillis: Long,
    /** Local delivery state: QUEUED, SENT, DELIVERED, READ. Transport fills these in later. */
    val state: String = STATE_QUEUED,
    /** Server message id once the relay has seen it; null while purely local. */
    val remoteId: String? = null,
    /** Voice note: the recording's id on the home Core; null for plain words. */
    val mediaId: String? = null,
    /** Voice note: the recording's shape — audio/mp4 (m4a) or audio/ogg. */
    val mediaMime: String? = null,
    /** Voice note: the recording's size in bytes, as the Core reported it. */
    val mediaSizeBytes: Long? = null,
    /** Voice note: where the recording rests on this phone, once it is here. */
    val mediaLocalPath: String? = null,
    /** The message's kind, as the Core's wire names it by its
     *  fields (item (c)): text | voice | system | proposal. A
     *  system line is the house speaking in the thread (e.g.
     *  "The bond is ended."); a proposal carries the Ring. */
    val kind: String = "text",
    /** Proposal messages only: the proposal's Core id. */
    val proposalId: String? = null,
    /** Proposal messages only: the stone chosen for the Ring. */
    val proposalStone: String? = null,
    /** Vanishing (EXPANSION.md §1): the fuse the sender chose,
     *  in seconds (an hour, a day, or a week); null = stays. */
    val vanishAfterSeconds: Long? = null,
    /** Vanishing: when this message goes, epoch millis. */
    val vanishesAtMillis: Long? = null,
) {
    companion object {
        const val STATE_QUEUED = "QUEUED"
        const val STATE_SENT = "SENT"
        const val STATE_DELIVERED = "DELIVERED"
        const val STATE_READ = "READ"
    }
}
