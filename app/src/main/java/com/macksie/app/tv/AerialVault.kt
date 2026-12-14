package com.macksie.app.tv

import com.macksie.app.iptv.IptvSource
import org.json.JSONObject
import java.io.File

/**
 * Where Aerial keeps the member's OWN IPTV login on this device, and
 * nowhere else.
 *
 * - It rests in one file in the app's private storage, sealed by [Sealer]
 *   (the Android Keystore in the app). The file never holds the codes in
 *   plain text.
 * - It is never mirrored to a Core, never offered to a troll record, never
 *   written to a log. This class has no road out: no network, no logging.
 * - Macksie ships no login of its own. An empty vault stays empty until the
 *   member types their own in.
 */
class AerialVault(dir: File, private val sealer: Sealer) {

    /** Seals and opens bytes. The app's one is the Keystore; tests bring a stand-in. */
    interface Sealer {
        fun seal(plain: ByteArray): String
        fun open(sealed: String): ByteArray
    }

    private val file = File(File(dir, "aerial").apply { mkdirs() }, "login.sealed")

    fun load(): IptvSource? = runCatching {
        if (!file.isFile) return null
        val json = JSONObject(String(sealer.open(file.readText()), Charsets.UTF_8))
        when (json.optString("kind")) {
            "xtream" -> IptvSource.Xtream(
                json.optString("server"), json.optString("username"), json.optString("password"),
            )
            "m3u" -> IptvSource.M3u(json.optString("url"))
            else -> null
        }
    }.getOrNull()

    fun save(source: IptvSource) {
        val json = JSONObject()
        when (source) {
            is IptvSource.Xtream -> json.put("kind", "xtream")
                .put("server", source.server)
                .put("username", source.username)
                .put("password", source.password)
            is IptvSource.M3u -> json.put("kind", "m3u").put("url", source.url)
            // A pasted playlist is a phone act; the TV has no paste road.
            IptvSource.M3uText -> return
        }
        val tmp = File(file.parentFile, "login.sealed.tmp")
        tmp.writeText(sealer.seal(json.toString().toByteArray(Charsets.UTF_8)))
        tmp.renameTo(file)
    }

    fun forget() {
        file.delete()
    }

    fun hasLogin(): Boolean = file.isFile

    companion object {
        /** What the member types: an Xtream login, or a playlist address. */
        fun fromEntry(server: String, username: String, password: String, playlist: String): IptvSource? {
            val list = playlist.trim()
            if (list.isNotEmpty()) {
                return if (looksLikeAddress(list)) IptvSource.M3u(list) else null
            }
            if (server.isBlank() || username.isBlank() || password.isBlank()) return null
            val address = server.trim().trimEnd('/')
            if (!looksLikeAddress(address)) return null
            return IptvSource.Xtream(address, username.trim(), password)
        }

        fun looksLikeAddress(text: String): Boolean {
            val t = text.trim().lowercase()
            return (t.startsWith("http://") || t.startsWith("https://")) && t.length > 10 && !t.contains(' ')
        }
    }
}

/** The app's Sealer: the Android Keystore, same wrap key as the session. */
object KeystoreSealer : AerialVault.Sealer {
    override fun seal(plain: ByteArray): String = com.macksie.app.security.KeystoreCrypto.encrypt(plain)
    override fun open(sealed: String): ByteArray = com.macksie.app.security.KeystoreCrypto.decrypt(sealed)
}
