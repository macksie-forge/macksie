package com.macksie.app.mail

import com.macksie.app.auth.SessionManager
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.net.HttpURLConnection
import java.net.URL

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
)

/**
 * The member's inbox as the Core reports it. When the founder has
 * not tied mail to the member's name, [mailSet] is false and the
 * letters are empty — the screen speaks that truth plainly rather
 * than inventing letters.
 */
data class MailInbox(
    val mailSet: Boolean,
    val address: String?,
    val letters: List<MailSummary>,
)

/**
 * The member's mail, read and written through the home Core. The
 * letters live on the kingdom's mail server; the Core is the road,
 * so — like the boards and the Table — this repository keeps no
 * Room copy of its own: a per-phone copy could only drift from the
 * mailbox itself. Reads go to the Core each time (v1).
 */
interface MailRepository {
    /** The newest letters of the inbox, newest first. */
    suspend fun inbox(): MailInbox

    /** One letter read whole. Reading marks it seen at the server. */
    suspend fun letter(uid: Long): MailLetter

    /** Send a letter as the member, from the member's own address. */
    suspend fun send(to: String, subject: String, body: String)
}

class HttpMailRepository(
    private val baseUrl: String,
    private val sessionManager: SessionManager,
) : MailRepository {

    override suspend fun inbox(): MailInbox {
        val json = request("GET", "/api/v1/mail?folder=INBOX&limit=30")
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
        )
    }

    override suspend fun letter(uid: Long): MailLetter {
        val json = request("GET", "/api/v1/mail/read?uid=$uid")
        return MailLetter(
            from = json.optString("from"),
            to = json.optString("to"),
            subject = json.optString("subject"),
            dateUnix = json.optLong("date_unix"),
            text = json.optString("text"),
            fromHtml = json.optBoolean("from_html"),
        )
    }

    override suspend fun send(to: String, subject: String, body: String) {
        val payload = JSONObject()
            .put("to", to)
            .put("subject", subject)
            .put("body", body)
        request("POST", "/api/v1/mail/send", payload)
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
 * be read, and a mailbox that counts as tied.
 */
class FakeMailRepository : MailRepository {

    private val summaries = listOf(
        MailSummary(2, "Dame <dame@macksie.com>", "The road is open", 1_795_867_200, false, false),
        MailSummary(1, "Dame <dame@macksie.com>", "A first letter, testing the road.", 1_795_000_000, true, true),
    )

    override suspend fun inbox(): MailInbox =
        MailInbox(mailSet = true, address = "knight@macksie.com", letters = summaries)

    override suspend fun letter(uid: Long): MailLetter {
        val summary = summaries.firstOrNull { it.uid == uid }
            ?: throw NoSuchElementException("No letter stands under that number.")
        return MailLetter(
            from = summary.from,
            to = "knight@macksie.com",
            subject = summary.subject,
            dateUnix = summary.dateUnix,
            text = "Good morrow.\n\nThese are the standing-in words of a letter not yet written. When the mail is tied to your name, the real ones will be read here.",
            fromHtml = false,
        )
    }

    override suspend fun send(to: String, subject: String, body: String) {
        // The stand-in keeps the letter; the real road sends it.
    }
}
