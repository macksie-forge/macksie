package com.macksie.app.meet

import com.macksie.app.bond.BondRepository
import com.macksie.app.troll.TrollRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.json.JSONObject
import java.io.File
import java.net.HttpURLConnection
import java.net.URL
import java.net.URLEncoder

/**
 * The Meet room's client (completion item (c) §2): ONE repository
 * over the entrance's meet roads, with two key sources chosen by
 * the key the visitor holds —
 *
 *  - MEMBER: a short-lived `mkp1.…` pass minted by the home Core
 *    (POST /api/v1/meet/pass), fetched fresh when the cached one
 *    nears expiry and carried as the Bearer key. The pass cache
 *    is the one device-only keeping in this item, and it lives
 *    only until the pass's own expiry (15 minutes).
 *  - TROLL: the existing troll session token, exactly as v1.
 *
 * Meet state itself lives in the entrance's store; nothing here
 * keeps a copy beyond downloaded media files cached for playback.
 */
class MeetRepository(
    private val entranceBaseUrl: String,
    private val trollRepository: TrollRepository,
    private val bondRepository: BondRepository?,
    private val mediaDir: File,
    /** True when the visitor holds a member session. */
    private val memberKey: Boolean,
) {
    class MeetFailure(val code: Int, message: String) : Exception(message)

    @Volatile
    private var cachedPass: String? = null

    val isMember: Boolean get() = memberKey

    private suspend fun key(): String {
        if (memberKey) {
            val now = System.currentTimeMillis() / 1000
            val held = cachedPass
            if (!MeetPass.needsRefresh(held, now)) return held!!
            val fresh = (bondRepository ?: throw MeetFailure(401, "No member key."))
                .meetPass()
            cachedPass = fresh
            return fresh
        }
        return trollRepository.key.value?.token
            ?: throw MeetFailure(401, "No troll key. Claim a name at the Troll Gate.")
    }

    /** Drop the cached pass (it lives only until expiry anyway). */
    fun forgetPass() {
        cachedPass = null
    }

    suspend fun enter(): JSONObject {
        val payload = JSONObject().put("oath", true)
        // The enter road also takes the pass in its body; the
        // Bearer line carries it too, and either opens the door.
        if (memberKey) payload.put("pass", key())
        return request("POST", "/api/v1/meet/enter", payload)
    }

    suspend fun state(): MeetState = MeetWire.parseState(request("GET", "/api/v1/meet/state", null))

    suspend fun uploadPhoto(bytes: ByteArray, mime: String): String {
        val json = JSONObject(String(raw("POST", "/api/v1/meet/photo", mime, bytes), Charsets.UTF_8))
        return json.getString("id")
    }

    suspend fun setProfile(symbols: List<String>, photoId: String, mode: String): MeetState {
        val payload = JSONObject()
            .put("symbols", org.json.JSONArray(symbols))
            .put("photoId", photoId)
            .put("mode", mode)
        request("POST", "/api/v1/meet/profile", payload)
        return state()
    }

    suspend fun cards(): Pair<String, List<MeetCard>> {
        val json = request("GET", "/api/v1/meet/cards", null)
        val arr = json.optJSONArray("cards") ?: return json.optString("mode") to emptyList()
        return json.optString("mode").ifBlank { "courting" } to
            (0 until arr.length()).map { MeetWire.parseCard(arr.getJSONObject(it)) }
    }

    suspend fun like(profileId: String): JSONObject =
        request("POST", "/api/v1/meet/like", JSONObject().put("profileId", profileId))

    suspend fun threads(): List<MeetThreadView> {
        val json = request("GET", "/api/v1/meet/threads", null)
        val arr = json.optJSONArray("threads") ?: return emptyList()
        return (0 until arr.length()).map { MeetWire.parseThreadView(arr.getJSONObject(it)) }
    }

    suspend fun thread(id: String): MeetThreadFull {
        val json = request("GET", "/api/v1/meet/thread?id=" + URLEncoder.encode(id, "UTF-8"), null)
        val arr = json.optJSONArray("messages")
        return MeetThreadFull(
            view = MeetWire.parseThreadView(json.getJSONObject("thread")),
            messages = if (arr == null) emptyList() else (0 until arr.length()).map {
                MeetWire.parseMessage(arr.getJSONObject(it))
            },
        )
    }

    suspend fun send(threadId: String, text: String): MeetThreadView {
        val json = request(
            "POST", "/api/v1/meet/thread/send",
            JSONObject().put("threadId", threadId).put("text", text),
        )
        return MeetWire.parseThreadView(json.getJSONObject("thread"))
    }

    suspend fun sendVoice(threadId: String, audioFile: File, mime: String): MeetThreadView {
        val bytes = withContext(Dispatchers.IO) { audioFile.readBytes() }
        val json = JSONObject(
            String(
                raw("POST", "/api/v1/meet/thread/voice?thread=" + URLEncoder.encode(threadId, "UTF-8"), mime, bytes),
                Charsets.UTF_8,
            )
        )
        return MeetWire.parseThreadView(json.getJSONObject("thread"))
    }

    suspend fun video(threadId: String, yes: Boolean): MeetThreadView {
        val json = request(
            "POST", "/api/v1/meet/thread/video",
            JSONObject().put("thread", threadId).put("yes", yes),
        )
        return MeetWire.parseThreadView(json.getJSONObject("thread"))
    }

    suspend fun callDone(threadId: String, callId: String): MeetThreadView {
        val json = request(
            "POST", "/api/v1/meet/thread/call-done",
            JSONObject().put("thread", threadId).put("callId", callId),
        )
        return MeetWire.parseThreadView(json.getJSONObject("thread"))
    }

    suspend fun reveal(threadId: String): MeetThreadView {
        val json = request("POST", "/api/v1/meet/thread/reveal", JSONObject().put("thread", threadId))
        return MeetWire.parseThreadView(json.getJSONObject("thread"))
    }

    suspend fun endThread(threadId: String) {
        request("POST", "/api/v1/meet/thread/end", JSONObject().put("threadId", threadId))
    }

    suspend fun reportThread(threadId: String, reason: String) {
        request("POST", "/api/v1/meet/report", JSONObject().put("threadId", threadId).put("reason", reason))
    }

    suspend fun reportCard(profileId: String, reason: String) {
        request("POST", "/api/v1/meet/report", JSONObject().put("profileId", profileId).put("reason", reason))
    }

    /** A face's bytes, fetched with the room's key (the photo road
     *  serves only oath'd visitors). Cached on this phone for the
     *  shelf's lifetime in the room. */
    suspend fun photoFile(photoUrl: String): File? {
        val id = photoUrl.substringAfter("id=", "")
        if (id.isBlank()) return null
        val cached = File(mediaDir, "photo-$id")
        if (cached.isFile) return cached
        val bytes = raw("GET", photoUrl, null, null)
        return withContext(Dispatchers.IO) {
            mediaDir.mkdirs()
            cached.writeBytes(bytes)
            cached
        }
    }

    /** A voice message's bytes, participants only, cached for playback. */
    suspend fun mediaFile(mediaId: String): File {
        val cached = File(mediaDir, "voice-$mediaId")
        if (cached.isFile) return cached
        val bytes = raw("GET", "/api/v1/meet/thread/media?id=" + URLEncoder.encode(mediaId, "UTF-8"), null, null)
        return withContext(Dispatchers.IO) {
            mediaDir.mkdirs()
            cached.writeBytes(bytes)
            cached
        }
    }

    fun absolute(path: String): String =
        if (path.startsWith("http")) path else entranceBaseUrl.trimEnd('/') + path

    private suspend fun request(method: String, path: String, payload: JSONObject?): JSONObject {
        val bytes = raw(
            method, path,
            if (payload != null) "application/json" else null,
            payload?.toString()?.toByteArray(Charsets.UTF_8),
        )
        return JSONObject(String(bytes, Charsets.UTF_8).ifBlank { "{}" })
    }

    private suspend fun raw(method: String, path: String, contentType: String?, payload: ByteArray?): ByteArray {
        val bearer = key()
        return withContext(Dispatchers.IO) {
            val url = if (path.startsWith("http")) path else entranceBaseUrl.trimEnd('/') + path
            val connection = URL(url).openConnection() as HttpURLConnection
            try {
                connection.requestMethod = method
                connection.connectTimeout = 10_000
                connection.readTimeout = 30_000
                connection.setRequestProperty("Authorization", "Bearer $bearer")
                if (payload != null) {
                    connection.doOutput = true
                    if (contentType != null) connection.setRequestProperty("Content-Type", contentType)
                    connection.outputStream.use { it.write(payload) }
                }
                val code = connection.responseCode
                val bytes = (if (code in 200..299) connection.inputStream else connection.errorStream)
                    ?.readBytes() ?: ByteArray(0)
                if (code !in 200..299) {
                    val message = runCatching { JSONObject(String(bytes, Charsets.UTF_8)).optString("error") }
                        .getOrNull()?.takeIf { it.isNotBlank() }
                        ?: "The entrance answered $code."
                    throw MeetFailure(code, message)
                }
                bytes
            } finally {
                connection.disconnect()
            }
        }
    }
}
