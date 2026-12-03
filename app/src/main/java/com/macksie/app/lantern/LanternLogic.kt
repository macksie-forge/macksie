package com.macksie.app.lantern

import java.net.URI
import java.net.URLEncoder

/**
 * Lantern — the built-in browser's pure heart (Run #3, Lane 4).
 *
 * The audit found NO browser in the Android app before this file:
 * no WebView usage anywhere in app/src, no browser screen. This
 * object is the same heart as the desktop's dist/lantern.js, in
 * Kotlin, so both surfaces open links by the same rules.
 *
 * THE RANKING (founder canon, settled): (1) a native app window
 * first — on Android that is Lantern's own in-app browser view;
 * (2) remote-browser streaming only when the member opted in;
 * (3) an allowed iframe/embed where a surface has one; (4) the
 * public-pages proxy, only for public logged-out pages. A
 * signed-in-looking page is NEVER proxied: the proxy step is
 * removed from its plan entirely.
 *
 * SEARCH: no web crawler or web index exists anywhere in the
 * Macksie trees (audit, 2026-12-03). What exists is Macksie's own
 * search — the unified in-app search and the Core's Commons
 * directory index. Words typed into Lantern are handed to that
 * search (the screen shows them as a Macksie search, in words).
 * In Tor mode, words go to Ahmia (ahmia.fi), the onion search
 * provider.
 *
 * TOR: explicit, per-window, opt-in. The Tor context is separate
 * and carries NO Macksie sign-in; Macksie addresses refuse Tor
 * mode; .onion addresses open only inside Tor mode. NO FAKE TOR:
 * no tor-android / Orbot dependency exists in this app and none
 * was honestly available to add, so the transport is a named
 * gap — [TOR_HONESTY] is the exact words the screen shows, and a
 * Tor window never silently falls back to a direct connection.
 */
object LanternLogic {

    const val TOR_HONESTY: String =
        "Tor mode is on for this window. This window is separate and signed out — " +
            "it carries no Macksie sign-in, and its cookies are kept apart and not saved. " +
            "Honest limit: this app has no Tor transport yet (no Orbot or tor-android " +
            "connection), so .onion addresses are recognised and held for Tor, but " +
            "nothing here travels the Tor network until a Tor transport is connected. " +
            "This window will not quietly use a direct connection instead."

    enum class How { NATIVE_WINDOW, REMOTE_STREAM, IFRAME, PROXY, MACKSIE_SEARCH, AHMIA, TOR_ONION, TOR_CLEARNET, IN_APP_ROUTE }

    data class Step(val how: How, val label: String, val url: String? = null, val available: Boolean = true, val whyUnavailable: String? = null)

    data class Plan(
        val steps: List<Step>,
        val chosen: How?,
        val refused: String? = null,
        val note: String? = null,
        val transportMissing: Boolean = false,
        val searchQuery: String? = null,
    )

    sealed interface Input {
        data object Empty : Input
        data class Route(val route: String) : Input
        data class Url(val url: String) : Input
        data class Search(val query: String) : Input
    }

    fun isMacksieHost(host: String?): Boolean {
        val h = host?.lowercase() ?: return false
        return h == "macksie.com" || h.endsWith(".macksie.com")
    }

    fun isOnionHost(host: String?): Boolean = host?.lowercase()?.endsWith(".onion") == true

    private val authPath = Regex("/(login|log-in|signin|sign-in|signup|sign-up|account|oauth|auth|session|sso)(/|$)")
    private val authKeys = setOf("token", "access_token", "session", "sessionid", "auth", "code", "api_key", "apikey", "password")

    /** Cautious heuristic: when in doubt, true — which only ever
     *  REMOVES the proxy road, the safe direction. */
    fun looksAuthenticated(url: String): Boolean {
        val uri = runCatching { URI(url) }.getOrNull() ?: return true
        if (authPath.containsMatchIn((uri.path ?: "").lowercase())) return true
        val keys = (uri.query ?: "").split("&").map { it.substringBefore("=").lowercase() }
        return keys.any { it in authKeys }
    }

    fun normalizeInput(raw: String): Input {
        val text = raw.trim()
        if (text.isEmpty()) return Input.Empty
        if (text.startsWith("#/")) return Input.Route(text)
        if (text.startsWith("http://", true) || text.startsWith("https://", true) || text.contains(".onion")) {
            return Input.Url(text)
        }
        if (!text.contains(" ") && Regex("^[^\\s]+\\.[a-z]{2,}([/?#]\\S*)?$", RegexOption.IGNORE_CASE).matches(text)) {
            return Input.Url("https://$text")
        }
        return Input.Search(text)
    }

    fun ahmiaSearchUrl(query: String): String =
        "https://ahmia.fi/search/?q=" + URLEncoder.encode(query, "UTF-8")

    /** The Tor window's context, as data the screen enforces:
     *  separate, no Macksie sign-in, cookies not persisted. */
    data class TorContext(val separate: Boolean, val carriesMacksieAuth: Boolean, val cookiesPersist: Boolean, val label: String)

    fun torContext(): TorContext = TorContext(
        separate = true,
        carriesMacksieAuth = false,
        cookiesPersist = false,
        label = "Tor window — separate and signed out",
    )

    fun planOpen(raw: String, torMode: Boolean, remoteOptIn: Boolean = false, iframeAllowed: Boolean = false): Plan {
        return when (val input = normalizeInput(raw)) {
            is Input.Empty -> Plan(emptyList(), null, refused = "Type an address, or words to search for.")
            is Input.Route -> Plan(
                listOf(Step(How.IN_APP_ROUTE, "Open inside Macksie", input.route)),
                How.IN_APP_ROUTE,
            )
            is Input.Search -> {
                if (torMode) {
                    Plan(
                        listOf(Step(How.AHMIA, "Search Ahmia (onion search)", ahmiaSearchUrl(input.query))),
                        How.AHMIA, note = TOR_HONESTY, transportMissing = true, searchQuery = input.query,
                    )
                } else {
                    Plan(
                        listOf(Step(How.MACKSIE_SEARCH, "Search Macksie — spaces, apps, people, files and the Commons directory")),
                        How.MACKSIE_SEARCH, searchQuery = input.query,
                    )
                }
            }
            is Input.Url -> planUrl(input.url, torMode, remoteOptIn, iframeAllowed)
        }
    }

    private fun planUrl(url: String, torMode: Boolean, remoteOptIn: Boolean, iframeAllowed: Boolean): Plan {
        val host = runCatching { URI(url).host }.getOrNull()
        if (isMacksieHost(host)) {
            return Plan(
                listOf(Step(How.NATIVE_WINDOW, "Open in Lantern's own view (your normal signed-in world stays in the app)", url)),
                How.NATIVE_WINDOW,
                note = if (torMode) "Macksie addresses never travel over Tor. This opens outside the Tor window." else null,
            )
        }
        if (isOnionHost(host)) {
            if (!torMode) {
                return Plan(emptyList(), null, refused = "That is a .onion address. It opens only in Tor mode — turn Tor mode on for this window first.")
            }
            return Plan(
                listOf(Step(How.TOR_ONION, "Open the .onion address in this Tor window", url, available = false, whyUnavailable = "No Tor transport is connected yet — the address is held, not opened directly.")),
                How.TOR_ONION, note = TOR_HONESTY, transportMissing = true,
            )
        }
        if (torMode) {
            return Plan(
                listOf(Step(How.TOR_CLEARNET, "Open in this Tor window", url, available = false, whyUnavailable = "No Tor transport is connected yet — a Tor window never falls back to a direct connection.")),
                How.TOR_CLEARNET, note = TOR_HONESTY, transportMissing = true,
            )
        }
        val steps = mutableListOf(Step(How.NATIVE_WINDOW, "Open in Lantern's own browser view", url))
        if (remoteOptIn) steps += Step(How.REMOTE_STREAM, "Open as a streamed remote browser (you turned this on)", url)
        if (iframeAllowed) steps += Step(How.IFRAME, "Show embedded", url)
        val authenticated = looksAuthenticated(url)
        if (!authenticated) {
            steps += Step(How.PROXY, "Open through the public-pages proxy", url, available = false,
                whyUnavailable = "The public-pages proxy is not built into the Core yet — this road is named in the ranking, not open yet.")
        }
        return Plan(
            steps, How.NATIVE_WINDOW,
            note = if (authenticated) "This looks like a signed-in page, so the public-pages proxy is not offered for it — a signed-in session is never proxied." else null,
        )
    }
}
