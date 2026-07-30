package com.macksie.home

import android.annotation.SuppressLint
import android.os.Bundle
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity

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

        webView = WebView(this).apply {
            settings.javaScriptEnabled = true
            settings.domStorageEnabled = true
            settings.mediaPlaybackRequiresUserGesture = true
            webViewClient = WebViewClient()
            webChromeClient = WebChromeClient()
            loadUrl("$coreUrl/iptv")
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
