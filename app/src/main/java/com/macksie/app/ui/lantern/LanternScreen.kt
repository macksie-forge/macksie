package com.macksie.app.ui.lantern
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.webkit.CookieManager
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Switch
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.compose.runtime.rememberCoroutineScope
import com.macksie.app.lantern.LanternLogic
import com.macksie.app.lantern.LanternRepository
import kotlinx.coroutines.launch
import com.macksie.app.ui.theme.GoldPale

/**
 * Lantern — the built-in browser (Run #3, Lane 4). The audit
 * found no browser and no WebView anywhere in this app; this is
 * the first one. It stands in the one-look style, labelled in
 * words, with the way out at its head (Back).
 *
 * Links open by the founder's ranking, computed by LanternLogic:
 * Lantern's own browser view first (the native window on a
 * phone), a streamed remote browser only if the member turns it
 * on, embedding where a surface has it, and the public-pages
 * proxy for public logged-out pages only — never for a
 * signed-in-looking page. Words search Macksie itself (the
 * search the audit found: the in-app unified search and the
 * Core's Commons directory); no web crawler exists and none is
 * pretended.
 *
 * Tor mode is an explicit switch for this window only. Its
 * WebView is a separate context: cookies off and never saved,
 * and it carries no Macksie sign-in — Macksie addresses refuse
 * Tor mode in the plan itself. NO FAKE TOR: the app has no Tor
 * transport yet, so Tor mode shows LanternLogic.TOR_HONESTY in
 * plain words and opens nothing over a direct connection.
 */
@Composable
fun LanternScreen(onBack: () -> Unit, proxyRepository: LanternRepository? = null) {
    var input by remember { mutableStateOf("") }
    var torMode by remember { mutableStateOf(false) }
    var remoteOptIn by remember { mutableStateOf(false) }
    var plan by remember { mutableStateOf<LanternLogic.Plan?>(null) }
    var viewUrl by remember { mutableStateOf<String?>(null) }
    var proxied by remember { mutableStateOf<LanternRepository.ProxiedPage?>(null) }
    var proxyNote by remember { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()
    val context = LocalContext.current

    Column(modifier = Modifier.fillMaxSize().padding(horizontal = 24.dp, vertical = 16.dp)) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("← BACK") }
            Text("LANTERN", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        }
        Text(
            "The built-in browser. An address opens in Lantern's own view first; " +
                "the other roads stand in order below, in words. Words instead of an " +
                "address search Macksie itself — its spaces, people, files and the " +
                "Commons directory.",
            style = MaterialTheme.typography.bodyMedium,
        )
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = input,
            onValueChange = { input = it },
            label = "Address, or words to search",
            modifier = Modifier.fillMaxWidth(),
            singleLine = true,
        )
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = {
                plan = LanternLogic.planOpen(input, torMode = torMode, remoteOptIn = remoteOptIn)
                viewUrl = null
                proxied = null
                proxyNote = null
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("OPEN") }
        Spacer(Modifier.height(8.dp))
        Row(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.weight(1f)) {
                Text("Tor mode for this window", style = MaterialTheme.typography.bodyLarge)
                Text(
                    "A separate, signed-out window. Macksie addresses refuse Tor mode; .onion addresses open only in it.",
                    style = MaterialTheme.typography.bodySmall,
                )
            }
            Switch(checked = torMode, onCheckedChange = { torMode = it; plan = null; viewUrl = null; proxied = null; proxyNote = null })
        }
        Row(modifier = Modifier.fillMaxWidth()) {
            Column(modifier = Modifier.weight(1f)) {
                Text("Streamed remote browser as a road", style = MaterialTheme.typography.bodyLarge)
                Text("Off unless you turn it on.", style = MaterialTheme.typography.bodySmall)
            }
            Switch(checked = remoteOptIn, onCheckedChange = { remoteOptIn = it })
        }
        if (torMode) {
            Spacer(Modifier.height(8.dp))
            Text(LanternLogic.TOR_HONESTY, style = MaterialTheme.typography.bodySmall)
        }
        Spacer(Modifier.height(12.dp))

        val currentPlan = plan
        val currentProxied = proxied
        if (currentProxied != null) {
            Text(
                "Showing through the public-pages proxy: ${currentProxied.url} — carried by your Core as a public, signed-out page: nothing of your sign-in was sent, and the page set no cookies.",
                style = MaterialTheme.typography.bodySmall,
            )
            MacksieSecondaryButton(onClick = { proxied = null }) { Text("CLOSE THIS VIEW") }
            Spacer(Modifier.height(8.dp))
            AndroidView(
                factory = {
                    WebView(context).apply {
                        webViewClient = WebViewClient()
                        settings.javaScriptEnabled = false
                        CookieManager.getInstance().setAcceptCookie(false)
                        CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)
                    }
                },
                update = { it.loadDataWithBaseURL(currentProxied.url, currentProxied.body, "text/html", "utf-8", null) },
                modifier = Modifier.fillMaxWidth().weight(1f),
            )
        } else if (viewUrl != null) {
            Text("Showing: $viewUrl", style = MaterialTheme.typography.bodySmall)
            MacksieSecondaryButton(onClick = { viewUrl = null }) { Text("CLOSE THIS VIEW") }
            Spacer(Modifier.height(8.dp))
            // A separate WebView per mode: the Tor window's view
            // never shares cookies with the normal window, and
            // neither view carries the member's Macksie sign-in
            // (the app's session lives outside WebView entirely).
            AndroidView(
                factory = {
                    WebView(context).apply {
                        webViewClient = WebViewClient()
                        settings.javaScriptEnabled = true
                        CookieManager.getInstance().setAcceptCookie(!torMode)
                        CookieManager.getInstance().setAcceptThirdPartyCookies(this, false)
                    }
                },
                update = { it.loadUrl(viewUrl!!) },
                modifier = Modifier.fillMaxWidth().weight(1f),
            )
        } else if (currentPlan != null) {
            Column(modifier = Modifier.verticalScroll(rememberScrollState())) {
                if (currentPlan.refused != null) {
                    Text(currentPlan.refused, style = MaterialTheme.typography.bodyMedium)
                }
                if (currentPlan.chosen == LanternLogic.How.MACKSIE_SEARCH) {
                    Text(
                        "“${currentPlan.searchQuery}” — search Macksie for this: its spaces, " +
                            "people and files are searched from the butterfly's own search, " +
                            "and businesses from the Commons. Lantern has no web crawler " +
                            "behind it and does not pretend to.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
                currentPlan.steps.forEachIndexed { index, step ->
                    Spacer(Modifier.height(8.dp))
                    Text("${index + 1}. ${step.label}", style = MaterialTheme.typography.bodyLarge)
                    if (!step.available && step.whyUnavailable != null) {
                        Text(step.whyUnavailable, style = MaterialTheme.typography.bodySmall)
                    } else if (step.url != null && (step.how == LanternLogic.How.NATIVE_WINDOW || step.how == LanternLogic.How.AHMIA)) {
                        MacksieSecondaryButton(onClick = { viewUrl = step.url }) { Text("OPEN THIS WAY") }
                    } else if (step.url != null && step.how == LanternLogic.How.PROXY && proxyRepository != null) {
                        MacksieSecondaryButton(onClick = {
                            val target = step.url
                            proxyNote = "Carrying that page through the public-pages proxy…"
                            scope.launch {
                                runCatching { proxyRepository.fetchPublicPage(target) }
                                    .onSuccess { page -> proxied = page; proxyNote = null }
                                    .onFailure { error -> proxyNote = error.message ?: "That page could not be carried through the proxy." }
                            }
                        }) { Text("OPEN THIS WAY") }
                    }
                }
                if (currentPlan.note != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(currentPlan.note, style = MaterialTheme.typography.bodySmall)
                }
                if (proxyNote != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(proxyNote!!, style = MaterialTheme.typography.bodySmall)
                }
            }
        }
    }
}
