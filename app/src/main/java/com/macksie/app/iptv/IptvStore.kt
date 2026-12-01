package com.macksie.app.iptv

import com.macksie.app.data.MemberRepository
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.withContext
import org.json.JSONArray
import org.json.JSONObject
import java.io.File

/**
 * The member's Channels keeping, and where it rests:
 *
 * - On this device, in the app's own files (iptv/keeping.json) —
 *   the website's localStorage, in the app's shape. A pasted
 *   playlist's text rests ONLY here, never anywhere else.
 * - For a member, mirrored to their own home Core's account
 *   record (the /me iptv field, set whole through
 *   POST /api/v1/accounts/iptv): the source + favourites, so one
 *   login finds their channels standing on the TV, the desktop,
 *   the next phone. The Core is the member's own machine; the
 *   public entrance still never stores a member's codes.
 * - For a troll key, the source may ALSO be kept in the mask's own
 *   troll record, by the mask's explicit act (the website's ⚿
 *   stone) — that road lives in the Channels room, through
 *   TrollRepository.setIptv.
 *
 * The merge law when both device and Core hold a keeping: the
 * Core's source wins (it is the shared truth), favourites are the
 * union, and a pasted text on this device is never displaced.
 */
class IptvStore(filesDir: File) {

    private val dir = File(filesDir, "iptv").apply { mkdirs() }
    private val file = File(dir, "keeping.json")

    private val _keeping = MutableStateFlow(IptvKeeping())
    val keeping: StateFlow<IptvKeeping> = _keeping

    suspend fun load(): IptvKeeping = withContext(Dispatchers.IO) {
        val read = runCatching {
            if (!file.isFile) return@runCatching IptvKeeping()
            parseKeeping(JSONObject(file.readText()))
        }.getOrDefault(IptvKeeping())
        _keeping.value = read
        read
    }

    suspend fun save(keeping: IptvKeeping) {
        _keeping.value = keeping
        withContext(Dispatchers.IO) {
            runCatching {
                val tmp = File(dir, "keeping.json.tmp")
                tmp.writeText(keepingJson(keeping).toString())
                tmp.renameTo(file)
            }
        }
    }

    /** Bring the Core's keeping home and merge it with this
     *  device's, by the merge law above. Returns the merged
     *  keeping (also saved on the device). A closed road leaves
     *  the device's keeping untouched and unharmed. */
    suspend fun pullFromCore(member: MemberRepository): IptvKeeping {
        val facts = member.meFacts()
        val core = facts.iptv ?: return _keeping.value
        val device = _keeping.value
        val merged = IptvKeeping(
            source = core.source ?: device.source,
            pastedText = device.pastedText,
            favorites = device.favorites + core.favorites,
        )
        save(merged)
        return merged
    }

    /** Set this device's keeping down on the member's own Core.
     *  A pasted playlist is never sent (the Core refuses it by
     *  design, as the website does): an m3u-text source pushes
     *  favourites only. Best effort — a closed road is the
     *  caller's to speak, never a silent loss on this device. */
    suspend fun pushToCore(member: MemberRepository) {
        val keeping = _keeping.value
        val coreSource = when (val source = keeping.source) {
            is IptvSource.Xtream, is IptvSource.M3u -> source
            else -> null
        }
        member.saveIptv(coreSource, keeping.favorites)
    }

    companion object {
        fun sourceJson(source: IptvSource): JSONObject = when (source) {
            is IptvSource.Xtream -> JSONObject()
                .put("kind", "xtream")
                .put("server", source.server)
                .put("username", source.username)
                .put("password", source.password)
            is IptvSource.M3u -> JSONObject()
                .put("kind", "m3u")
                .put("url", source.url)
            IptvSource.M3uText -> JSONObject().put("kind", "m3u-text")
        }

        fun parseSource(json: JSONObject?): IptvSource? {
            if (json == null) return null
            return when (json.optString("kind")) {
                "xtream" -> IptvSource.Xtream(
                    server = json.optString("server"),
                    username = json.optString("username"),
                    password = json.optString("password"),
                )
                "m3u" -> IptvSource.M3u(url = json.optString("url"))
                "m3u-text" -> IptvSource.M3uText
                else -> null
            }
        }

        fun keepingJson(keeping: IptvKeeping): JSONObject {
            val json = JSONObject()
            keeping.source?.let { json.put("source", sourceJson(it)) }
            if (keeping.pastedText.isNotEmpty()) json.put("pastedText", keeping.pastedText)
            json.put("favorites", JSONArray(keeping.favorites.toList()))
            return json
        }

        fun parseKeeping(json: JSONObject): IptvKeeping {
            val favorites = mutableSetOf<String>()
            val array = json.optJSONArray("favorites")
            if (array != null) {
                for (index in 0 until array.length()) {
                    array.optString(index).ifBlank { null }?.let { favorites += it }
                }
            }
            return IptvKeeping(
                source = parseSource(json.optJSONObject("source")),
                pastedText = json.optString("pastedText"),
                favorites = favorites,
            )
        }
    }
}
