package com.macksie.home

import android.annotation.SuppressLint
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Toast
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import uniffi.macksie_core_ffi.localAuthToken

/**
 * Thin native shell around Core's shared IPTV module.
 *
 * No Javascript bridge is exposed and Macksie does not persist the provider
 * password. The page and catalog adapter live in Core so Linux and Android
 * use the same protocol and interface.
 */
class IptvActivity : ComponentActivity() {
    private lateinit var webView: WebView

    @SuppressLint("SetJavaScriptEnabled")
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val coreUrl = intent.getStringExtra(EXTRA_CORE_URL)
            ?.trim()
            ?.trimEnd('/')
            .orEmpty()
        if (!coreUrl.startsWith("http://") && !coreUrl.startsWith("https://")) {
            finish()
            return
        }
        if (coreUrl != EMBEDDED_CORE_URL) {
            Toast.makeText(this, "IPTV currently requires this phone’s embedded Core.", Toast.LENGTH_LONG).show()
            finish()
            return
        }

        webView = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.mediaPlaybackRequiresUserGesture = true
            webViewClient = object : WebViewClient() {
                override fun shouldOverrideUrlLoading(
                    view: WebView?,
                    request: android.webkit.WebResourceRequest,
                ): Boolean {
                    val uri = request.url
                    if (uri.path.orEmpty().contains("/live/") && uri.scheme in setOf("http", "https")) {
                        try {
                            val intent = Intent(Intent.ACTION_VIEW, Uri.parse(uri.toString()))
                            startActivity(Intent.createChooser(intent, "Play IPTV stream"))
                        } catch (_: Exception) {
                            Toast.makeText(this@IptvActivity, "No compatible external player is installed.", Toast.LENGTH_LONG).show()
                        }
                        return true
                    }
                    return false
                }
            }
            webChromeClient = WebChromeClient()
            loadUrl(
                "$coreUrl/iptv",
                mapOf("Authorization" to "Bearer ${localAuthToken()}"),
            )
        }
        setContentView(webView)
    }

    @Deprecated("Deprecated in Java")
    override fun onBackPressed() {
        if (webView.canGoBack()) {
            webView.goBack()
        } else {
            super.onBackPressed()
        }
    }

    companion object {
        const val EXTRA_CORE_URL = "core_url"
    }
}
