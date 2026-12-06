package com.macksie.app.mail

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Core's own mail sentences, pinned whole (core/src/routes/mail.rs,
 * core/src/mail.rs, core/src/friends.rs). The faces speak these words
 * exactly; the wire tests pin them so a drift on either side is caught.
 */
object MailWords {
    /** A member with no mail key tied (core/src/mail.rs UNSET_WORDS). */
    const val UNSET: String = "Mail is not set for this member."

    /** The family version's contact refusal (friends::CONTACT_WORDS). */
    const val CONTACT: String = "There is no road between you two in the family version."

    /** The Hunt freeze, spoken on every speaking road. */
    const val FROZEN: String =
        "Your account stands frozen under a Hunt case. You may read, and you may appeal — but you may not speak until the Table has reviewed it."

    /** A letter is read by its number (routes/mail.rs). */
    const val READ_BY_NUMBER: String = "A letter is read by its number."

    /** No letter stands under that number. */
    const val NO_LETTER: String = "No letter stands under that number."

    /** That folder does not stand in this mailbox. */
    const val NO_FOLDER: String = "That folder does not stand in this mailbox."

    /** The address a letter cannot travel to (core/src/mail.rs). */
    const val BAD_ADDRESS: String = "That is not an address a letter can travel to."

    /** A subject over the line (core/src/mail.rs). */
    const val SUBJECT_LINE: String = "A subject is a line, not a letter."

    /** A letter over the weight the road carries (core/src/mail.rs). */
    const val TOO_HEAVY: String = "That letter is too heavy to carry."

    /** The mail road itself is closed (core/src/mail.rs). */
    const val ROAD_CLOSED: String = "The mail road is closed just now."

    /** One plain sentence over the grown-up Mail face. */
    const val INTRO: String =
        "Your letters, read and written through your home. Reading a letter marks it read."

    /** The note the face speaks when a letter is on the road. */
    const val SENT_NOTE: String = "Sent. The letter is on the road."
}

/**
 * One letter as the list speaks of it: who sent it, its subject,
 * when it landed, whether it has been read, and whether a parcel
 * (an attachment) rides with it — v1 names the parcel but does
 * not open it.
 */
data class MailSummary(
    val uid: Long,
    val from: String,
    val subject: String,
    val dateUnix: Long,
    val seen: Boolean,
    val hasAttachment: Boolean,
)

/** One letter read whole: the plain words of it. When the letter
 *  only ever had HTML, the Core strips it to text and [fromHtml]
 *  says so. */
data class MailLetter(
    val from: String,
    val to: String,
    val subject: String,
    val dateUnix: Long,
    val text: String,
    val fromHtml: Boolean,
    val uid: Long = 0,
)

/**
 * The member's letters in one folder as the Core reports them.
 * When the founder has not tied mail to the member's name,
 * [mailSet] is false and the letters are empty — the screen
 * speaks that truth plainly rather than inventing letters.
 * The folder is the road's own word: "INBOX" for letters in,
 * "Sent" for letters sent.
 */
data class MailInbox(
    val mailSet: Boolean,
    val address: String?,
    val letters: List<MailSummary>,
    val folder: String = "INBOX",
)

/**
 * The mail wire: the exact shapes the Core's mail roads speak
 * (core/src/routes/mail.rs), kept apart from the transport so
 * the wire tests can read real answer bodies without a network.
 */
object MailWire {

    /** The list answer: {member, address?, mail_set, folder?, letters[]}. */
    fun parseInbox(json: JSONObject): MailInbox {
        val lettersJson = json.optJSONArray("letters")
        val letters = if (lettersJson == null) emptyList() else (0 until lettersJson.length()).map { index ->
            val letter = lettersJson.getJSONObject(index)
            MailSummary(
                uid = letter.getLong("uid"),
                from = letter.optString("from"),
                subject = letter.optString("subject"),
                dateUnix = letter.optLong("date_unix"),
                seen = letter.optBoolean("seen"),
                hasAttachment = letter.optBoolean("has_attachment"),
            )
        }
        return MailInbox(
            mailSet = json.optBoolean("mail_set"),
            address = json.optString("address").takeIf { it.isNotBlank() },
            letters = letters,
            folder = json.optString("folder").takeIf { it.isNotBlank() } ?: "INBOX",
        )
    }

    /** The read answer: {member, uid, from, to, subject, date_unix, text, from_html}. */
    fun parseLetter(json: JSONObject): MailLetter = MailLetter(
        from = json.optString("from"),
        to = json.optString("to"),
        subject = json.optString("subject"),
        dateUnix = json.optLong("date_unix"),
        text = json.optString("text"),
        fromHtml = json.optBoolean("from_html"),
        uid = json.optLong("uid"),
    )

    /** The send body the road takes: {to, subject, body}. */
    fun buildSendBody(to: String, subject: String, body: String): JSONObject = JSONObject()
        .put("to", to)
        .put("subject", subject)
        .put("body", body)

    /** A letter's read state, in plain words. */
    fun readStateWords(seen: Boolean): String = if (seen) "Read" else "Not yet read"

    /** The address a reply travels to: the bare address inside
     *  a "Name <address>" sender line, or the line itself when
     *  it already stands bare. */
    fun replyAddress(from: String): String {
        val open = from.indexOf('<')
        val close = from.indexOf('>', startIndex = if (open >= 0) open else 0)
        return if (open >= 0 && close > open) from.substring(open + 1, close).trim()
        else from.trim()
    }

    /** The subject a reply carries: the letter's own, with the
     *  one plain prefix, never doubled. */
    fun replySubject(subject: String): String {
        val trimmed = subject.trim()
        if (trimmed.isEmpty()) return "Re: your letter"
        return if (trimmed.startsWith("Re:")) trimmed else "Re: $trimmed"
    }
}

/**
 * The member's mail, read and written through the home Core. The
 * letters live on the kingdom's mail server; the Core is the road,
 * so — like the boards and the Table — this repository keeps no
 * Room copy of its own: a per-phone copy could only drift from the
 * mailbox itself. Reads go to the Core each time (v1).
 */
interface MailRepository {
    /** The newest letters of a folder, newest first. */
    suspend fun inbox(folder: String = "INBOX"): MailInbox

    /** One letter read whole. Reading marks it seen at the server. */
    suspend fun letter(uid: Long, folder: String = "INBOX"): MailLetter

    /** Send a letter as the member, from the member's own address. */
    suspend fun send(to: String, subject: String, body: String)
}

class HttpMailRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : MailRepository {

    override suspend fun inbox(folder: String): MailInbox {
        val query = "folder=${URLEncoder.encode(folder, "UTF-8")}&limit=30"
        return MailWire.parseInbox(request("GET", "/api/v1/mail?$query"))
    }

    override suspend fun letter(uid: Long, folder: String): MailLetter {
        val query = "uid=$uid&folder=${URLEncoder.encode(folder, "UTF-8")}"
        return MailWire.parseLetter(request("GET", "/api/v1/mail/read?$query"))
    }

    override suspend fun send(to: String, subject: String, body: String) {
        request("POST", "/api/v1/mail/send", MailWire.buildSendBody(to, subject, body))
    }

    private suspend fun request(method: String, path: String, payload: JSONObject? = null): JSONObject {
        val session = sessionManager.current()
            ?: throw HttpFailure(401, "There is no session to read with.")
        return withContext(Dispatchers.IO) {
            val connection = URL(baseUrl.trimEnd('/') + path)
                .openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 15_000
                connection.readTimeout = 35_000
                connection.setRequestProperty(
                    "Authorization",
                    "Bearer ${session.tokens.accessToken}",
                )
                if (payload != null) {
                    connection.doOutput = true
                    connection.setRequestProperty("Content-Type", "application/json")
                    connection.outputStream.use { it.write(payload.toString().toByteArray(Charsets.UTF_8)) }
                }
                val code = connection.responseCode
                val text = (
                    if (code in 200..299) connection.inputStream else connection.errorStream
                    )?.bufferedReader()?.readText().orEmpty()
                if (code !in 200..299) {
                    val message = runCatching {
                        JSONObject(text).optString("error")
                    }.getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The mail answered $code."
                    throw HttpFailure(code, message)
                }
                if (text.isBlank()) JSONObject() else JSONObject(text)
            } finally {
                connection.disconnect()
            }
        }
    }

    class HttpFailure(val code: Int, message: String) : Exception(message)
}

/**
 * Offline stand-in: two letters standing where the real ones will
 * be read, and a mailbox that counts as tied. A letter sent through
 * the stand-in stands in its Sent folder, as a real one does.
 */
class FakeMailRepository : MailRepository {

    private val summaries = listOf(
        MailSummary(2, "Dame <dame@macksie.com>", "The road is open", 1_795_867_200, false, false),
        MailSummary(1, "Dame <dame@macksie.com>", "A first letter, testing the road.", 1_795_000_000, true, true),
    )

    private val sentSummaries = mutableListOf<MailSummary>()
    private val sentBodies = mutableMapOf<Long, String>()
    private var nextSentUid = 101L

    override suspend fun inbox(folder: String): MailInbox = when (folder) {
        "Sent" -> MailInbox(mailSet = true, address = "maxwell@macksie.com", letters = sentSummaries.toList(), folder = "Sent")
        else -> MailInbox(mailSet = true, address = "maxwell@macksie.com", letters = summaries, folder = "INBOX")
    }

    override suspend fun letter(uid: Long, folder: String): MailLetter {
        val sent = sentSummaries.firstOrNull { it.uid == uid }
        if (sent != null) {
            return MailLetter(
                from = sent.from,
                to = "dame@macksie.com",
                subject = sent.subject,
                dateUnix = sent.dateUnix,
                text = sentBodies[uid] ?: "",
                fromHtml = false,
                uid = uid,
            )
        }
        val summary = summaries.firstOrNull { it.uid == uid }
            ?: throw NoSuchElementException("No letter stands under that number.")
        return MailLetter(
            from = summary.from,
            to = "maxwell@macksie.com",
            subject = summary.subject,
            dateUnix = summary.dateUnix,
            text = "Good morrow.\n\nThese are the standing-in words of a letter not yet written. When the mail is tied to your name, the real ones will be read here.",
            fromHtml = false,
            uid = uid,
        )
    }

    override suspend fun send(to: String, subject: String, body: String) {
        val uid = nextSentUid++
        sentSummaries.add(
            0,
            MailSummary(uid, "maxwell@macksie.com", subject, 1_795_867_200, true, false),
        )
        sentBodies[uid] = body
    }
}
