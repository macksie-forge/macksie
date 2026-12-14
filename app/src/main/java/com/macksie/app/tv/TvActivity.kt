package com.macksie.app.tv

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.troll.LocalTroll
import com.macksie.app.ui.theme.CosmicField
import com.macksie.app.ui.theme.MacksieTheme
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import java.io.File

/**
 * The TV face's entry: the LEANBACK_LAUNCHER door. Same app, same Core
 * client, same troll and session as the phone face; only the room around it
 * is built for a remote.
 */
class TvActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        val app = application as MacksieApp
        setContent {
            MacksieTheme(forceDark = true) {
                CosmicField(modifier = Modifier.fillMaxSize()) { TvRoot(app, onLeave = { finish() }) }
            }
        }
    }

    override fun onStop() {
        // Nothing keeps playing behind a TV that has gone to another app.
        (application as MacksieApp).playerHost.stop()
        super.onStop()
    }
}

@Composable
fun TvRoot(app: MacksieApp, onLeave: () -> Unit) {
    var room by remember { mutableStateOf(TvRoom.HOME) }
    val session by app.sessionManager.session.collectAsState()
    LaunchedEffect(Unit) { runCatching { app.sessionManager.current() } }

    // The TV opens as a working troll, like the phone: made on first open, no login.
    var standing by remember { mutableStateOf<LocalTroll.Standing?>(null) }
    LaunchedEffect(room) {
        standing = withContext(Dispatchers.Default) { runCatching { app.localTroll.standing() }.getOrNull() }
    }
    val vault = remember { AerialVault(File(app.filesDir, "tv"), KeystoreSealer) }
    val member = session?.accountName

    BackHandler(enabled = room != TvRoom.HOME) { room = TvNav.back(room) ?: TvRoom.HOME }

    // A member session arriving while on the sign-in room goes home.
    LaunchedEffect(member) { if (member != null && room == TvRoom.SIGN_IN) room = TvRoom.HOME }

    val shown = TvNav.resolve(room, member != null)
    val home = { room = TvRoom.HOME }
    when (shown) {
        TvRoom.HOME -> TvHome(
            who = member ?: standing?.displayName ?: "Troll",
            memberName = member,
            kept = standing?.saved == true,
            onOpen = { room = TvNav.resolve(it, member != null) },
        )
        TvRoom.AERIAL -> TvAerial(app, vault, onBack = home)
        TvRoom.PHOTOS -> TvPhotos(app.libraryRepository, onBack = home)
        TvRoom.FILES -> TvFiles(app, app.libraryRepository, onBack = home)
        TvRoom.IVY -> TvIvy(app, onBack = home)
        TvRoom.HARP -> com.macksie.app.ui.harp.HarpScreen(
            repository = app.harpRepository,
            playerHost = app.playerHost,
            onBack = home,
            commentsRepository = app.threadCommentsRepository,
        )
        TvRoom.USB -> TvUsb(onBack = home)
        TvRoom.KEEP -> com.macksie.app.ui.troll.KeepScreen(
            troll = app.localTroll,
            onKept = { standing = it; room = TvRoom.HOME },
            onBack = home,
        )
        TvRoom.SIGN_IN -> TvSignIn(onBack = home)
    }
}

@Composable
private fun TvSignIn(onBack: () -> Unit) {
    var join by remember { mutableStateOf(false) }
    BackHandler { if (join) join = false else onBack() }
    if (join) {
        com.macksie.app.ui.devices.DeviceJoinScreen(onBack = { join = false })
        return
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 48.dp)) {
        Text("Sign in", style = TvType.Title)
        Spacer(Modifier.height(12.dp))
        Text(
            "Photos, Files, Ivy and Harp come from your own nodes. Use a phone that is already signed in to say YES to a code shown here. Aerial and USB work without signing in.",
            style = TvType.Body,
        )
        Spacer(Modifier.height(32.dp))
        TvButton("Show a code to approve on my phone", onClick = { join = true })
        Spacer(Modifier.height(16.dp))
        TvButton("Back", onClick = onBack)
    }
}
