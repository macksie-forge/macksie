package com.macksie.app.talk

import com.macksie.app.auth.SessionManager
import com.macksie.app.data.MessageRepository
import com.macksie.app.data.RoomMessageRepository
import com.macksie.app.data.db.ContactEntity
import com.macksie.app.data.db.MessageDao
import com.macksie.app.data.db.MessageEntity
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.coroutineScope
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.Flow
import kotlinx.coroutines.flow.first
import kotlinx.coroutines.flow.emitAll
import kotlinx.coroutines.flow.flow
import kotlinx.coroutines.isActive
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * Talk over the wire. [RoomMessageRepository] stays the record on
 * the phone — the UI only ever reads it, which is the design — and
 * this repository keeps that record honest against the home Core:
 * a send goes to the Core first and lands in the local store with
 * its server id, and while a thread is on screen a poll every few
 * seconds pulls everything newer than the newest server id the
 * phone holds for that thread.
 *
 * Identity is the member's own session, exactly as the seeds
 * service: the access token from [SessionManager] rides every
 * request and the Core resolves who is speaking from it. The
 * sender is never claimed by the client.
 *
 * Offline honesty: a send that cannot reach home is kept locally
 * as QUEUED — visible and unsent — and every sync flushes the
 * queue before it pulls (see [flushQueued], item (c) §1c).
 * A message the other member sent while this phone was away
 * arrives on the next poll — or on the wake's knock, when the
 * member has opened the ear (see [syncNow] and the wake
 * package): the knock carries no words, it only sends this
 * repository to fetch, exactly as a poll would.
 *
 * Voice notes (v2) ride the same honesty: a recording is uploaded
 * first and then sent as a message naming the upload, and a
 * received note's bytes are fetched on first hearing and cached
 * in [mediaDir] beside the record, so a note once heard is heard
 * from the phone, not fetched again.
 */
class HttpMessagesRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
    private val local: RoomMessageRepository,
    private val messageDao: MessageDao,
    private val mediaDir: File,
) : MessageRepository {

    override fun observeContacts(): Flow<List<ContactEntity>> = local.observeContacts()

    override fun observeThread(contactAccount: String): Flow<List<MessageEntity>> = flow {
        coroutineScope {
            val poll = launch {
                while (isActive) {
                    runCatching { syncThread(contactAccount) }
                    delay(POLL_INTERVAL_MS)
                }
            }
            try {
                emitAll(local.observeThread(contactAccount))
            } finally {
                poll.cancel()
            }
        }
    }

    /**
     * Fetch every known conversation now, whether or not any
     * thread is on screen — the wake's errand (wake/WakeService):
     * a knock on the member's ntfy topic lands here, and the
     * words are pulled from the Core exactly as a poll pulls
     * them. Best-effort per conversation: one thread's failure
     * never silences the others.
     */
    suspend fun syncNow() {
        val contacts = local.observeContacts().first()
        for (contact in contacts) {
            runCatching { syncThread(contact.accountName) }
        }
    }

    override suspend fun ensureContact(
        accountName: String,
        displayName: String,
        email: String?,
    ) = local.ensureContact(accountName, displayName, email)

    override suspend fun send(
        contactAccount: String,
        body: String,
        vanishAfterSeconds: Long?,
    ): Long {
        val sent = try {
            postMessage(contactAccount, body, vanishAfterSeconds = vanishAfterSeconds)
        } catch (refused: HttpFailure) {
            // A refusal is not an unreachable home: the Core has
            // spoken, in plain words (the family version's contact
            // rule is one such refusal), and the sentence must
            // reach the member whole — never swallowed into the
            // queue as if home were merely away.
            if (refused.code == 403) throw refused
            null
        }
            // Unreachable home: the words wait on the phone as QUEUED.
            ?: return local.send(contactAccount, body, vanishAfterSeconds)
        local.ensureContact(contactAccount, contactAccount.displayName())
        return messageDao.insert(
            MessageEntity(
                contactAccount = contactAccount,
                outgoing = true,
                body = sent.body,
                sentAtMillis = sent.sentAtMillis,
                state = MessageEntity.STATE_SENT,
                remoteId = sent.id.toString(),
                vanishAfterSeconds = sent.vanishAfterSeconds,
                vanishesAtMillis = sent.vanishesAtMillis,
            )
        )
    }

    override suspend fun receive(
        contactAccount: String,
        body: String,
        sentAtMillis: Long,
    ): Long = local.receive(contactAccount, body, sentAtMillis)

    override suspend fun sendVoice(contactAccount: String, audioFile: File, mime: String): Long {
        val uploaded = runCatching { uploadMedia(audioFile, mime) }.getOrNull()
            // Unreachable home: the note waits on the phone as QUEUED.
            ?: return local.sendVoice(contactAccount, audioFile, mime)
        val sent = try {
            postMessage(contactAccount, "", uploaded.id)
        } catch (refused: HttpFailure) {
            // The same refusal rule as a text send: a spoken
            // refusal (403) reaches the member whole.
            if (refused.code == 403) throw refused
            null
        }
            // The recording is held at home but the message failed:
            // the note still waits on the phone. The held copy is
            // the owner's alone and harms nothing.
            ?: return local.sendVoice(contactAccount, audioFile, mime)
        local.ensureContact(contactAccount, contactAccount.displayName())
        val cached = File(mediaDir, "${uploaded.id}.${extensionFor(mime)}")
        withContext(Dispatchers.IO) {
            mediaDir.mkdirs()
            audioFile.copyTo(cached, overwrite = true)
        }
        return messageDao.insert(
            MessageEntity(
                contactAccount = contactAccount,
                outgoing = true,
                body = sent.body,
                sentAtMillis = sent.sentAtMillis,
                state = MessageEntity.STATE_SENT,
                remoteId = sent.id.toString(),
                mediaId = uploaded.id,
                mediaMime = mime,
                mediaSizeBytes = uploaded.sizeBytes,
                mediaLocalPath = cached.absolutePath,
            )
        )
    }

    override suspend fun mediaFile(message: MessageEntity): File? {
        local.mediaFile(message)?.let { return it }
        val mediaId = message.mediaId ?: return null
        val bytes = runCatching { downloadMedia(mediaId) }.getOrNull() ?: return null
        val cached = File(mediaDir, "$mediaId.${extensionFor(message.mediaMime ?: VoiceRecorder.MIME)}")
        withContext(Dispatchers.IO) {
            mediaDir.mkdirs()
            cached.writeBytes(bytes)
        }
        messageDao.setMediaLocalPath(message.id, cached.absolutePath)
        return cached
    }

    private fun extensionFor(mime: String): String = if (mime == "audio/ogg") "ogg" else "m4a"


    /**
     * Send what waited (item (c) §1c). AUDIT FINDING, 2026-11-29:
     * before this, NOTHING flushed — a queued text waited forever
     * exactly as a queued voice did (the v1 note below said as
     * much). Now every sync first walks the thread's QUEUED
     * outgoing rows, oldest first, and sends each the way a fresh
     * send goes: words by the message road, a voice by upload
     * then message. The first failure stops the walk — home is
     * still away — and the rest keep waiting, honestly QUEUED.
     */
    private suspend fun flushQueued(contactAccount: String) {
        val queued = messageDao.queuedOutgoing(contactAccount)
        for (row in queued) {
            val sent = runCatching {
                val localPath = row.mediaLocalPath
                if (localPath != null) {
                    val file = File(localPath)
                    val uploaded = uploadMedia(file, row.mediaMime ?: VoiceRecorder.MIME)
                    val message = postMessage(contactAccount, "", uploaded.id)
                    messageDao.markVoiceSent(
                        row.id, message.id.toString(), MessageEntity.STATE_SENT,
                        uploaded.id, uploaded.sizeBytes,
                    )
                    message
                } else {
                    val message = postMessage(
                        contactAccount, row.body,
                        vanishAfterSeconds = row.vanishAfterSeconds,
                    )
                    messageDao.markSent(row.id, message.id.toString(), MessageEntity.STATE_SENT)
                    message
                }
            }.getOrNull() ?: return
            // A flushed row now holds a server id the pull below
            // would meet again; findByRemoteId keeps it singular.
        }
    }

    /** Pull everything newer than the newest server id held for this thread. */
    private suspend fun syncThread(contactAccount: String) {
        val me = sessionManager.current()?.accountName ?: return
        flushQueued(contactAccount)
        val cursor = messageDao.latestRemoteId(contactAccount)?.toLongOrNull() ?: 0L
        val messages = get("/api/v1/talk?since=$cursor").getJSONArray("messages")
        for (index in 0 until messages.length()) {
            val parsed = TalkWire.parse(messages.getJSONObject(index))
            val remoteId = parsed.remoteId.toString()
            if (messageDao.findByRemoteId(remoteId) != null) continue
            val outgoing = parsed.isOutgoing(me)
            val other = parsed.otherParty(me)
            // The pair world has one thread; a stranger's words are not it.
            if (other != contactAccount) continue
            local.ensureContact(other, other.displayName())
            messageDao.insert(
                MessageEntity(
                    contactAccount = other,
                    outgoing = outgoing,
                    body = parsed.body,
                    sentAtMillis = parsed.sentAtMillis,
                    state = if (outgoing) {
                        MessageEntity.STATE_SENT
                    } else {
                        MessageEntity.STATE_DELIVERED
                    },
                    remoteId = remoteId,
                    mediaId = parsed.mediaId,
                    mediaMime = parsed.mediaMime,
                    mediaSizeBytes = parsed.mediaSizeBytes,
                    kind = parsed.kind,
                    proposalId = parsed.proposalId,
                    proposalStone = parsed.proposalStone,
                    vanishAfterSeconds = parsed.vanishAfterSeconds,
                    vanishesAtMillis = parsed.vanishesAtMillis,
                )
            )
        }
    }

    private data class SentMessage(
        val id: Long,
        val body: String,
        val sentAtMillis: Long,
        val vanishAfterSeconds: Long? = null,
        val vanishesAtMillis: Long? = null,
    )

    private suspend fun postMessage(
        to: String,
        body: String,
        attachmentId: String? = null,
        vanishAfterSeconds: Long? = null,
    ): SentMessage {
        val payload = JSONObject().put("to", to).put("body", body)
        if (attachmentId != null) payload.put("attachment", attachmentId)
        if (vanishAfterSeconds != null) payload.put("vanish_after_seconds", vanishAfterSeconds)
        val json = post("/api/v1/talk", payload)
        return SentMessage(
            id = json.getLong("id"),
            body = json.optString("body"),
            sentAtMillis = json.getLong("sent_at_unix") * 1000,
            vanishAfterSeconds = if (json.has("vanish_after_seconds")) {
                json.optLong("vanish_after_seconds")
            } else {
                null
            },
            vanishesAtMillis = if (json.has("vanishes_at_unix")) {
                json.optLong("vanishes_at_unix") * 1000
            } else {
                null
            },
        )
    }

    private data class UploadedMedia(val id: String, val sizeBytes: Long)

    /** Speak a recording to the Core; the answer names it. */
    private suspend fun uploadMedia(audioFile: File, mime: String): UploadedMedia {
        val bytes = withContext(Dispatchers.IO) { audioFile.readBytes() }
        val json = JSONObject(
            String(rawBytes("POST", "/api/v1/talk/media", mime, bytes), Charsets.UTF_8)
        )
        return UploadedMedia(json.getString("id"), json.getLong("size_bytes"))
    }

    /** Bring a recording home from the Core. */
    private suspend fun downloadMedia(mediaId: String): ByteArray =
        rawBytes("GET", "/api/v1/talk/media?id=$mediaId", null, null)

    /**
     * The byte-shaped sibling of [request]: same session, same
     * vague failures, but the payload and the answer are raw
     * bytes — a recording up, a recording down.
     */
    private suspend fun rawBytes(
        method: String,
        path: String,
        contentType: String?,
        payload: ByteArray?,
    ): ByteArray {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 30_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", contentType)
                    connection.outputStream.use { stream -> stream.write(payload) }
                }
                val code = connection.responseCode
                val bytes = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.readBytes() ?: ByteArray(0)
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(String(bytes, Charsets.UTF_8)).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Talk service answered $code."
                    throw HttpFailure(code, message)
                }
                bytes
            } finally {
                connection.disconnect()
            }
        }
    }

    private suspend fun get(path: String): JSONObject = request("GET", path, null)

    private suspend fun post(path: String, payload: JSONObject): JSONObject =
        request("POST", path, payload)

    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to speak with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 10_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { stream ->
                        stream.write(payload.toString().toByteArray(Charsets.UTF_8))
                    }
                }
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The Talk service answered $code."
                    throw HttpFailure(code, message)
                }
                JSONObject(text)
            } finally {
                connection.disconnect()
            }
        }
    }

    private fun String.displayName(): String = replaceFirstChar { it.uppercase() }

    class HttpFailure(val code: Int, message: String) : Exception(message)

    private companion object {
        const val POLL_INTERVAL_MS = 4_000L
    }
}
