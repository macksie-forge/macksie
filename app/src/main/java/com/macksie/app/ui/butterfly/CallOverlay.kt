package com.macksie.app.ui.butterfly
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.ContextCompat
import com.macksie.app.calls.CallUiState
import com.macksie.app.calls.CallViewModel
import org.webrtc.SurfaceViewRenderer

/**
 * The call surface inside Talk (calls-v1): two plain buttons start
 * a call with the counterpart; an invitation rings here; in a call
 * the two faces stand over the thread. Permissions (microphone,
 * camera) are asked for only when a call actually starts — the
 * same courtesy as the voice note's microphone.
 */
@Composable
fun CallControls(counterpart: String, callVm: CallViewModel) {
    val context = LocalContext.current
    val state by callVm.state.collectAsState()

    val permissions = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestMultiplePermissions(),
    ) { }

    fun ensurePermissions(video: Boolean, then: () -> Unit) {
        val wanted = mutableListOf(Manifest.permission.RECORD_AUDIO)
        if (video) wanted += Manifest.permission.CAMERA
        val missing = wanted.filter {
            ContextCompat.checkSelfPermission(context, it) != PackageManager.PERMISSION_GRANTED
        }
        if (missing.isEmpty()) {
            then()
        } else {
            permissions.launch(missing.toTypedArray())
            // The member taps again once leave is given — v1 keeps
            // the ask and the act as two honest steps.
        }
    }

    LaunchedEffect(counterpart) { callVm.startWatching(counterpart) }

    Column(modifier = Modifier.fillMaxWidth()) {
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieSecondaryButton(onClick = { ensurePermissions(false) { callVm.startCall(counterpart, "voice") } }) {
                Text("Voice call")
            }
            MacksieSecondaryButton(onClick = { ensurePermissions(true) { callVm.startCall(counterpart, "video") } }) {
                Text("Video call")
            }
        }
        when (val s = state) {
            is CallUiState.Ringing -> {
                Spacer(Modifier.height(8.dp))
                Surface(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text(
                            if (s.outgoing) {
                                "Calling ${s.call.to}…"
                            } else {
                                "${s.call.from} is calling (${s.call.kind})…"
                            },
                        )
                        Spacer(Modifier.height(8.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            if (!s.outgoing) {
                                MacksieButton(onClick = {
                                    ensurePermissions(s.call.kind == "video") { callVm.accept() }
                                }) { Text("Answer") }
                                MacksieSecondaryButton(onClick = { callVm.decline() }) { Text("Decline") }
                            } else {
                                MacksieSecondaryButton(onClick = { callVm.hangup() }) { Text("Cancel") }
                            }
                        }
                    }
                }
            }

            is CallUiState.InCall -> {
                Spacer(Modifier.height(8.dp))
                Surface(modifier = Modifier.fillMaxWidth()) {
                    Column(modifier = Modifier.padding(12.dp)) {
                        Text("In call — ${s.connection}")
                        if (s.call.kind == "video") {
                            CallVideoViews(callVm)
                        }
                        Spacer(Modifier.height(8.dp))
                        MacksieSecondaryButton(onClick = { callVm.hangup() }) { Text("Hang up") }
                    }
                }
            }

            is CallUiState.Note -> {
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(s.text)
                    MacksieSecondaryButton(onClick = { callVm.dismissNote() }) { Text("OK") }
                }
            }

            CallUiState.Idle -> {}
        }
    }
}

@Composable
private fun CallVideoViews(callVm: CallViewModel) {
    // The renderers are created here and registered with the
    // ViewModel; the engine binds its tracks into them at start.
    Box(modifier = Modifier.fillMaxWidth().height(240.dp)) {
        AndroidView(
            factory = { ctx ->
                SurfaceViewRenderer(ctx).also { callVm.remoteRenderer = it }
            },
            modifier = Modifier.fillMaxSize(),
        )
        AndroidView(
            factory = { ctx ->
                SurfaceViewRenderer(ctx).also { callVm.localRenderer = it }
            },
            modifier = Modifier
                .padding(8.dp)
                .height(90.dp)
                .fillMaxWidth(0.3f),
        )
    }
}
