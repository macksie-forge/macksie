package com.macksie.app.tv

import android.view.ViewGroup
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.focusable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.itemsIndexed
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.input.key.Key
import androidx.compose.ui.input.key.KeyEventType
import androidx.compose.ui.input.key.key
import androidx.compose.ui.input.key.onPreviewKeyEvent
import androidx.compose.ui.input.key.type
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.media3.ui.PlayerView
import com.macksie.app.MacksieApp
import com.macksie.app.iptv.IptvChannel
import com.macksie.app.iptv.IptvParse
import com.macksie.app.iptv.IptvSource
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.MacksieTextField
import kotlinx.coroutines.launch

/**
 * Aerial: live TV from the member's OWN IPTV login, on the big screen.
 *
 * - The login is typed by the member here and rests only in [AerialVault]
 *   (sealed, private to this device). It is not mirrored to a Core, not shared
 *   with any other member, not logged. Macksie ships none: with no login,
 *   this room is only the empty form.
 * - The catalogue and playback ride the same Channels gate the phone uses
 *   ([com.macksie.app.iptv.IptvRepository]); nothing here talks to a provider
 *   by any other road.
 * - Remote: Up/Down move the list, Page by Left/Right on a channel, OK plays;
 *   in the picture Up/Down change channel, OK shows the name, Back returns.
 */
@Composable
fun TvAerial(app: MacksieApp, vault: AerialVault, onBack: () -> Unit) {
    val scope = rememberCoroutineScope()
    var source by remember { mutableStateOf(vault.load()) }
    var note by remember { mutableStateOf<String?>(null) }
    var channels by remember { mutableStateOf<List<IptvChannel>?>(null) }
    var groupNames by remember { mutableStateOf<Map<String, String>>(emptyMap()) }
    var group by remember { mutableStateOf<String?>(null) }
    var playing by remember { mutableStateOf<Int?>(null) }
    var attempt by remember { mutableStateOf(0) }

    val repository = app.iptvRepository

    LaunchedEffect(source, attempt) {
        val s = source ?: return@LaunchedEffect
        channels = null
        note = "Reading your channels…"
        runCatching {
            when (s) {
                is IptvSource.Xtream -> {
                    val names = runCatching { repository.liveCategories(s).associate { it.id to it.name } }
                        .getOrDefault(emptyMap())
                    names to repository.liveStreams(s)
                }
                is IptvSource.M3u ->
                    emptyMap<String, String>() to IptvParse.parseM3u(repository.m3u(s.url), IptvParse.originOf(s.url))
                IptvSource.M3uText -> emptyMap<String, String>() to emptyList()
            }
        }.fold(
            onSuccess = { (names, list) ->
                groupNames = names
                channels = list
                note = if (list.isEmpty()) "No channels came back from that login." else null
            },
            onFailure = {
                channels = emptyList()
                note = it.message ?: "Your channel list could not be loaded."
            },
        )
    }

    val shown = remember(channels, group) {
        channels.orEmpty().filter { group == null || it.group == group }
    }

    fun start(index: Int) {
        val channel = shown.getOrNull(index) ?: return
        playing = index
        scope.launch {
            runCatching { repository.playAddress(channel.url, channel.origin) }.fold(
                onSuccess = {
                    app.playerHost.play(it, channel.name, "Aerial", PlayerHost.Kind.LIVE, true)
                },
                onFailure = { note = it.message ?: "That channel would not open." },
            )
        }
    }

    BackHandler {
        when {
            playing != null -> { app.playerHost.stop(); playing = null }
            else -> onBack()
        }
    }

    val index = playing
    if (index != null) {
        AerialPicture(
            host = app.playerHost,
            title = shown.getOrNull(index)?.name.orEmpty(),
            note = note,
            onStep = { delta ->
                val next = (index + delta).coerceIn(0, (shown.size - 1).coerceAtLeast(0))
                if (next != index) start(next)
            },
        )
        return
    }

    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 40.dp)) {
        Text("Aerial", style = TvType.Title)
        Spacer(Modifier.height(4.dp))
        note?.let { Text(it, style = TvType.Quiet) }
        Spacer(Modifier.height(16.dp))
        if (source == null) {
            AerialLoginForm(
                onSave = { saved ->
                    vault.save(saved)
                    source = saved
                },
                onBack = onBack,
            )
        } else {
            Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
                TvButton("Back", onClick = onBack)
                TvButton("Read again", onClick = { attempt++ })
                if (groupNames.isNotEmpty()) {
                    val ids = listOf<String?>(null) + groupNames.keys.sorted()
                    TvButton(
                        "Group: " + (group?.let { groupNames[it] } ?: "All"),
                        onClick = { group = ids[(ids.indexOf(group) + 1) % ids.size] },
                    )
                }
                TvButton("Forget this login", onClick = {
                    vault.forget()
                    source = null
                    channels = null
                    note = "Your login is forgotten on this TV."
                })
            }
            Spacer(Modifier.height(16.dp))
            val listState = rememberLazyListState()
            val first = remember { FocusRequester() }
            LaunchedEffect(shown.size) { if (shown.isNotEmpty()) runCatching { first.requestFocus() } }
            LazyColumn(state = listState, verticalArrangement = Arrangement.spacedBy(10.dp)) {
                itemsIndexed(shown, key = { i, c -> "$i-${c.key}" }) { i, channel ->
                    TvTarget(
                        onClick = { start(i) },
                        requester = if (i == 0) first else null,
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        Text(channel.name, style = TvType.Body, maxLines = 1)
                    }
                }
            }
        }
    }
}

@Composable
private fun AerialLoginForm(onSave: (IptvSource) -> Unit, onBack: () -> Unit) {
    var server by remember { mutableStateOf("") }
    var user by remember { mutableStateOf("") }
    var pass by remember { mutableStateOf("") }
    var playlist by remember { mutableStateOf("") }
    var problem by remember { mutableStateOf<String?>(null) }
    Column(verticalArrangement = Arrangement.spacedBy(10.dp)) {
        Text(
            "Bring your own login. It stays on this TV and nowhere else. Macksie has none to give you.",
            style = TvType.Body,
        )
        MacksieTextField(server, { server = it }, label = "Server address (https://…)", singleLine = true, modifier = Modifier.fillMaxWidth())
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            MacksieTextField(user, { user = it }, label = "Username", singleLine = true, modifier = Modifier.weight(1f))
            MacksieTextField(
                pass, { pass = it }, label = "Password", singleLine = true,
                visualTransformation = PasswordVisualTransformation(),
                keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Password),
                modifier = Modifier.weight(1f),
            )
        }
        Text("or a playlist address instead:", style = TvType.Quiet)
        MacksieTextField(playlist, { playlist = it }, label = "Playlist address (https://….m3u)", singleLine = true, modifier = Modifier.fillMaxWidth())
        problem?.let { Text(it, style = TvType.Body) }
        Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            TvButton("Back", onClick = onBack)
            TvButton("Keep this login on this TV", onClick = {
                val made = AerialVault.fromEntry(server, user, pass, playlist)
                if (made == null) problem = "Fill in the server, username and password, or one playlist address. Addresses start with https://"
                else onSave(made)
            })
        }
    }
}

@Composable
private fun AerialPicture(host: PlayerHost, title: String, note: String?, onStep: (Int) -> Unit) {
    var showName by remember { mutableStateOf(true) }
    val grab = remember { FocusRequester() }
    LaunchedEffect(Unit) { grab.requestFocus() }
    LaunchedEffect(title, showName) {
        if (showName) { kotlinx.coroutines.delay(3500); showName = false }
    }
    Box(
        Modifier
            .fillMaxSize()
            .focusRequester(grab)
            .onPreviewKeyEvent { e ->
                if (e.type != KeyEventType.KeyDown) return@onPreviewKeyEvent false
                when (e.key) {
                    Key.DirectionUp, Key.ChannelUp -> { onStep(-1); showName = true; true }
                    Key.DirectionDown, Key.ChannelDown -> { onStep(1); showName = true; true }
                    Key.DirectionCenter, Key.Enter -> { showName = !showName; true }
                    else -> false
                }
            }
            .focusable(),
    ) {
        AndroidView(
            factory = { context ->
                PlayerView(context).apply {
                    layoutParams = ViewGroup.LayoutParams(ViewGroup.LayoutParams.MATCH_PARENT, ViewGroup.LayoutParams.MATCH_PARENT)
                    useController = false
                    player = host.player
                }
            },
            update = { if (it.player != host.player) it.player = host.player },
            onRelease = { it.player = null },
            modifier = Modifier.fillMaxSize(),
        )
        if (showName || note != null) {
            Text(
                (note ?: title),
                style = TvType.Title,
                modifier = Modifier.padding(48.dp).align(androidx.compose.ui.Alignment.BottomStart),
            )
        }
    }
}
