package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.data.MemberRepository
import com.macksie.app.iptv.IptvRepository
import com.macksie.app.iptv.IptvStore
import com.macksie.app.iptv.RecordingsStore
import com.macksie.app.player.PlayerHost
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.porch.PublicPost
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.iptv.ChannelsRoom
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale

/**
 * The Ivy and the Harp (completion item (b)): the two showcase
 * rooms, standing in the app where they stand on the website —
 * the Ivy at 11 for moving pictures, the Harp at 20 for sound.
 * Their walls are the Table's placed stones, and every stone now
 * PLAYS where it stands, through the house player.
 *
 * The Ivy's stones carry the website's classes, by their measured
 * length: SHORT under three minutes, MIDDLE under thirty-three,
 * LONG beyond. A stone whose length was never measured stands in
 * the whole wall only — the room does not guess its class.
 *
 * Within the Ivy stands the Channels: the member's own
 * television, from a source they bring themselves.
 */

private sealed interface WallReading {
    data object OnTheRoad : WallReading
    data class InHand(val posts: List<PublicPost>) : WallReading
    data class Refused(val reason: String) : WallReading
}

@Composable
private fun ShowcaseWall(
    emptyNote: String,
    playerHost: PlayerHost?,
    repository: EntranceRepository,
    trollRepository: TrollRepository?,
    ownName: String?,
    load: suspend () -> List<PublicPost>,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<WallReading>(WallReading.OnTheRoad) }
    LaunchedEffect(attempt) {
        reading = WallReading.OnTheRoad
        reading = runCatching { load() }.fold(
            onSuccess = { WallReading.InHand(it) },
            onFailure = { WallReading.Refused(it.message ?: "The wall could not be read.") },
        )
    }
    when (val state = reading) {
        WallReading.OnTheRoad -> Text(
            "On the road…",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        is WallReading.Refused -> Column {
            Text(
                "This room stands dim just now.",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Text(state.reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            Spacer(Modifier.height(12.dp))
            MacksieButton(onClick = { attempt++ }) { Text("↻ Try again") }
        }
        is WallReading.InHand -> PostList(
            posts = state.posts,
            emptyNote = emptyNote,
            trollRepository = trollRepository,
            ownName = ownName,
            playerHost = playerHost,
            repository = repository,
        )
    }
}

/** The class of a stone by its measured length, in the website's
 *  own words. Null: no length was ever measured. */
fun classOfStone(durationSec: Int?): String? = when {
    durationSec == null -> null
    durationSec < 180 -> "SHORT"
    durationSec < 33 * 60 -> "MIDDLE"
    else -> "LONG"
}

@Composable
fun IvyRoom(
    repository: EntranceRepository,
    playerHost: PlayerHost?,
    iptvRepository: IptvRepository?,
    iptvStore: IptvStore?,
    memberRepository: MemberRepository?,
    memberSignedIn: Boolean,
    trollRepository: TrollRepository?,
    ownName: String? = null,
    recordingsStore: RecordingsStore?,
    channelsInstalled: Boolean = true,
    onTakeChannels: (() -> Unit)? = null,
) {
    var atFeed by remember { mutableStateOf(false) }
    if (atFeed) {
        // The Ivy feed (Run #3, Lane 1b): full-screen vertical clips,
        // Following | Latest, on the member's own Core.
        val app = LocalContext.current.applicationContext as com.macksie.app.MacksieApp
        com.macksie.app.ui.ivy.IvyFeedScreen(
            repository = app.ivyRepository,
            playerHost = playerHost,
            // Not the troll key name this room also carries: the feed's
            // self-follow guard rests on the Core's own refusal instead.
            ownName = null,
            onBack = { atFeed = false },
        )
        return
    }
    var atChannels by remember { mutableStateOf(false) }
    if (atChannels && iptvRepository != null && iptvStore != null && playerHost != null) {
        ChannelsRoom(
            repository = iptvRepository,
            store = iptvStore,
            memberRepository = memberRepository,
            memberSignedIn = memberSignedIn,
            trollRepository = trollRepository,
            trollKeyHeld = ownName != null,
            playerHost = playerHost,
            recordingsStore = recordingsStore,
            onBack = { atChannels = false },
            libraryRepository = (LocalContext.current.applicationContext as com.macksie.app.MacksieApp).libraryRepository,
        )
        return
    }
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<WallReading>(WallReading.OnTheRoad) }
    var stoneClass by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(attempt) {
        reading = WallReading.OnTheRoad
        reading = runCatching { repository.ivy() }.fold(
            onSuccess = { WallReading.InHand(it) },
            onFailure = { WallReading.Refused(it.message ?: "The wall could not be read.") },
        )
    }
    Column(modifier = Modifier.fillMaxSize()) {
        // The feed: the Ivy's moving pictures as a vertical river —
        // Following first, then Latest, newest first, no algorithm.
        MacksieButton(
            onClick = { atFeed = true },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("▶ THE IVY FEED — clips from your people") }
        Text(
            "Full-screen clips, swiped through one at a time. Following and Latest only — newest first, nothing ranked, nothing recommended.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
            modifier = Modifier.padding(top = 6.dp),
        )
        Spacer(Modifier.height(16.dp))
        // The Channels: a full television of one's own, one door
        // inside the Ivy — big button, per the house's new law.
        // When the channels kit is not on the member's butterfly
        // (Kit Wall W1, §2.2), the shelf stands where the door
        // stood: the name dimmed, the resting line, and a TAKE
        // that opens the Wall at the channels kit.
        if (channelsInstalled) {
            MacksieButton(
                onClick = { atChannels = true },
                modifier = Modifier.fillMaxWidth(),
            ) { Text("❧ CHANNELS — your own television") }
            Text(
                "Bring your own source — an Xtream login or a playlist. " +
                    "Your codes are never kept by the entrance, and nobody's channels are preloaded here.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
                modifier = Modifier.padding(top = 6.dp),
            )
        } else {
            com.macksie.app.ui.wall.WallShelfDoor(
                roomName = "THE CHANNELS",
                shelfLine = com.macksie.app.wall.WallWords.CHANNELS_SHELF_LINE,
                onTake = { onTakeChannels?.invoke() },
            )
        }
        Spacer(Modifier.height(16.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            val classes = listOf<String?>(null, "SHORT", "MIDDLE", "LONG")
            for (choice in classes) {
                val label = choice ?: "ALL"
                if (stoneClass == choice) {
                    MacksieButton(onClick = { stoneClass = choice }) { Text(label) }
                } else {
                    MacksieSecondaryButton(onClick = { stoneClass = choice }) { Text(label) }
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        when (val state = reading) {
            WallReading.OnTheRoad -> Text(
                "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            is WallReading.Refused -> Column {
                Text(
                    "This room stands dim just now.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Text(state.reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { attempt++ }) { Text("↻ Try again") }
            }
            is WallReading.InHand -> PostList(
                posts = state.posts.filter {
                    stoneClass == null || classOfStone(it.durationSec) == stoneClass
                },
                emptyNote = if (stoneClass == null) {
                    "Nothing climbs the Ivy yet. The Table has placed no moving picture here."
                } else {
                    "No $stoneClass stones stand on the Ivy."
                },
                playerHost = playerHost,
                repository = repository,
            )
        }
    }
}

@Composable
fun HarpRoom(
    repository: EntranceRepository,
    playerHost: PlayerHost?,
    trollRepository: TrollRepository?,
    ownName: String?,
) {
    ShowcaseWall(
        emptyNote = "The Harp is silent. The Table has placed no sounding stone here.",
        playerHost = playerHost,
        repository = repository,
        trollRepository = trollRepository,
        ownName = ownName,
    ) { repository.harp() }
}
