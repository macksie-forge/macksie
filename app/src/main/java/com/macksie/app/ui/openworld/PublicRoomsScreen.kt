package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.LineTone
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import android.content.Intent
import android.net.Uri
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.porch.BankView
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.porch.LibraryShelf
import com.macksie.app.porch.PublicBoard
import com.macksie.app.porch.PublicBoardPosts
import com.macksie.app.porch.PublicPost
import com.macksie.app.split.SplitRepository
import com.macksie.app.split.SplitView
import com.macksie.app.troll.TrollRepository
import com.macksie.app.ui.theme.Brass
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Hairline
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import androidx.compose.runtime.rememberCoroutineScope
import com.macksie.app.ui.troll.TrollBridgeRoom
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.security.MessageDigest

/**
 * The public reading rooms (APP-OPEN-WORLD.md Slice 1): native,
 * read-only, keyless. Every room is fed by the entrance's public
 * APIs through [EntranceRepository]; no login is asked for any of
 * it. The chrome leads with the room's sign; people's content —
 * post words, book titles, board names — keeps its words, and the
 * Charter keeps its text whole. A room that cannot be reached
 * stands dim with its reason. Nothing here invents a figure, a
 * post, or a work.
 */

/** A room's reading: still on the road, in hand, or refused. */
private sealed interface Reading<out T> {
    data object OnTheRoad : Reading<Nothing>
    data class InHand<T>(val value: T) : Reading<T>
    data class Refused(val reason: String) : Reading<Nothing>
}

@Composable
fun PublicRoomScreen(
    room: PublicRoom,
    repository: EntranceRepository,
    onBack: () -> Unit,
    trollRepository: TrollRepository? = null,
    trollKeyName: String? = null,
    podcastRepository: com.macksie.app.podcast.PodcastRepository? = null,
    heraldRepository: com.macksie.app.herald.HeraldRepository? = null,
    playerHost: com.macksie.app.player.PlayerHost? = null,
    iptvRepository: com.macksie.app.iptv.IptvRepository? = null,
    iptvStore: com.macksie.app.iptv.IptvStore? = null,
    memberRepository: com.macksie.app.data.MemberRepository? = null,
    memberSignedIn: Boolean = false,
    recordingsStore: com.macksie.app.iptv.RecordingsStore? = null,
    splitRepository: SplitRepository? = null,
    bankRepository: com.macksie.app.bank.BankRepository? = null,
    wallInstalled: Set<String>? = null,
    onTakeChannels: (() -> Unit)? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("The Butterfly") }
            Spacer(Modifier.size(4.dp))
            Column {
                Text(
                    room.sigil,
                    style = MaterialTheme.typography.headlineMedium,
                    color = GoldBright,
                )
                Text(
                    room.roomName,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    room.note,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
        Spacer(Modifier.height(16.dp))
        when (room) {
            PublicRoom.LIBRARY -> LibraryRoom(repository)
            PublicRoom.CHARTER -> CharterRoom()
            PublicRoom.PLAZA -> PostsRoom(
                emptyNote = "Nothing stands in the Plaza yet. The Table has placed nothing here.",
                trollRepository = trollRepository,
                ownName = trollKeyName,
                playerHost = playerHost,
                repository = repository,
            ) { repository.plaza() }
            PublicRoom.COMMONS -> PostsRoom(
                emptyNote = "Nothing stands in the Commons yet. The Table has placed nothing here.",
                trollRepository = trollRepository,
                ownName = trollKeyName,
                playerHost = playerHost,
                repository = repository,
            ) { repository.commons() }
            PublicRoom.BRIDGE -> if (trollRepository != null) {
                TrollBridgeRoom(
                    entranceRepository = repository,
                    trollRepository = trollRepository,
                )
            } else {
                PostsRoom(
                    emptyNote = "The board is empty. No troll has posted where anyone can see.",
                ) { repository.trollBoard() }
            }
            PublicRoom.BOARDS -> BoardsRoom(repository, trollRepository, trollKeyName)
            PublicRoom.BANK -> BankRoom(repository, splitRepository, bankRepository)
            PublicRoom.FORGE -> ForgeRoom(repository)
            PublicRoom.IVY -> IvyRoom(
                repository = repository,
                playerHost = playerHost,
                iptvRepository = iptvRepository,
                iptvStore = iptvStore,
                memberRepository = memberRepository,
                memberSignedIn = memberSignedIn,
                trollRepository = trollRepository,
                ownName = trollKeyName,
                recordingsStore = recordingsStore,
                channelsInstalled = wallInstalled?.contains("channels") ?: true,
                onTakeChannels = onTakeChannels,
            )
            PublicRoom.HARP -> HarpRoom(
                repository = repository,
                playerHost = playerHost,
                trollRepository = trollRepository,
                ownName = trollKeyName,
            )
            PublicRoom.HERALD -> if (heraldRepository != null) {
                HeraldRoom(
                    repository = repository,
                    heraldRepository = heraldRepository,
                    podcastRepository = podcastRepository,
                    trollRepository = trollRepository,
                    trollKeyName = trollKeyName,
                    playerHost = playerHost,
                )
            } else if (podcastRepository != null) {
                PodcastRoom(podcastRepository, playerHost)
            } else {
                Text(
                    "The shelf stands elsewhere just now.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }
    }
}

/** The dim, honest failure state every room shares. */
@Composable
private fun RefusedPanel(reason: String, onRetry: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "This room stands dim just now.",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onRetry) { Text("↻ Try again") }
    }
}

@Composable
private fun OnTheRoadNote() {
    Text(
        "On the road…",
        style = MaterialTheme.typography.bodyMedium,
        color = VioletPale,
    )
}

/* ------------------------------- Library ------------------------------- */

@Composable
private fun LibraryRoom(repository: EntranceRepository) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<Reading<LibraryShelf>>(Reading.OnTheRoad) }
    LaunchedEffect(attempt) {
        reading = Reading.OnTheRoad
        reading = runCatching { repository.library() }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "This list could not be loaded. Check your connection and tap Try again.") },
        )
    }
    val context = LocalContext.current
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> RefusedPanel(state.reason) { attempt++ }
        is Reading.InHand -> {
            val shelf = state.value
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                if (shelf.fromCache) {
                    item {
                        Text(
                            "The shelf as last seen — the road is closed just now.",
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(8.dp))
                    }
                }
                items(shelf.works, key = { it.id }) { work ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                runCatching {
                                    context.startActivity(
                                        Intent(Intent.ACTION_VIEW, Uri.parse(work.source)),
                                    )
                                }
                            }
                            .padding(vertical = 8.dp),
                    ) {
                        Text(
                            work.title,
                            style = MaterialTheme.typography.titleMedium,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            listOfNotNull(
                                work.author.ifBlank { null },
                                work.year?.toString(),
                            ).joinToString("·"),
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "${work.license} · ${work.sourceName}",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                    Hairline()
                }
            }
        }
    }
}

/* ------------------------------- Charter ------------------------------- */

/** The bundle's seal: sha256 of assets/charter.txt as extracted
 *  from the canonical page (entrance public/charter.html, whose own
 *  sha256 at bundling was 33727658f935697f2074add5401d24b7789883041985
 *  d431c982e510b5165a2c). A bundle that fails its seal is not law
 *  and is not shown as law. */
private const val CHARTER_BUNDLE_SHA256 =
    "21035d8eabe433d9ba59dc1df05a90ac8688065d4455549e7e2512018766541d"

@Composable
private fun CharterRoom() {
    val context = LocalContext.current
    var reading by remember { mutableStateOf<Reading<String>>(Reading.OnTheRoad) }
    LaunchedEffect(Unit) {
        reading = withContext(Dispatchers.IO) {
            runCatching {
                val bytes = context.assets.open("charter.txt").use { it.readBytes() }
                val digest = MessageDigest.getInstance("SHA-256")
                    .digest(bytes).joinToString("") { "%02x".format(it) }
                if (digest != CHARTER_BUNDLE_SHA256) {
                    throw IllegalStateException("The copy does not match its seal.")
                }
                String(bytes, Charsets.UTF_8)
            }.fold(
                onSuccess = { Reading.InHand(it) },
                onFailure = { Reading.Refused(it.message ?: "This page could not be loaded. Check your connection and tap Try again.") },
            )
        }
    }
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> TabletPanel(modifier = Modifier.fillMaxWidth()) {
            Text(
                "The stone stands dim.",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(state.reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        }
        is Reading.InHand -> {
            val blocks = state.value.split("\n\n").map { it.trim() }.filter { it.isNotEmpty() }
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                items(blocks) { block ->
                    val heading = block.length <= 42 && block == block.uppercase()
                    Text(
                        block,
                        style = if (heading) {
                            MaterialTheme.typography.titleMedium
                        } else {
                            MaterialTheme.typography.bodyLarge
                        },
                        color = if (heading) GoldPale else VioletPale,
                        modifier = Modifier.padding(vertical = 6.dp),
                    )
                }
            }
        }
    }
}

/* -------------------------------- Bank --------------------------------- */

@Composable
private fun BankRoom(repository: EntranceRepository, splitRepository: SplitRepository? = null, bankRepository: com.macksie.app.bank.BankRepository? = null) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<Reading<BankView>>(Reading.OnTheRoad) }
    var splitAttempt by remember { mutableIntStateOf(0) }
    var splitReading by remember { mutableStateOf<Reading<SplitView>>(Reading.OnTheRoad) }
    LaunchedEffect(attempt) {
        reading = Reading.OnTheRoad
        reading = runCatching { repository.bank() }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "This video could not be loaded. Check your connection and tap Try again.") },
        )
    }
    LaunchedEffect(splitAttempt) {
        splitReading = Reading.OnTheRoad
        splitReading = runCatching {
            (splitRepository ?: throw IllegalStateException(
                "The Split is a member's reading — it stands behind the member door, not on the porch.",
            )).split()
        }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "This page could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> RefusedPanel(state.reason) { attempt++ }
        is Reading.InHand -> Column(modifier = Modifier.fillMaxWidth()) {
            BankStone(state.value, splitReading) { splitAttempt++ }
            if (bankRepository != null) {
                Spacer(Modifier.height(24.dp))
                Hairline()
                Spacer(Modifier.height(16.dp))
                com.macksie.app.ui.bank.BankFace(bankRepository)
            }
        }
    }
}

@Composable
private fun BankStone(
    view: BankView,
    splitReading: Reading<SplitView>,
    onSplitRetry: () -> Unit,
) {
    if (!view.configured) {
        // The unlit stone: 33 dark sockets, no figures, exactly as
        // the website serves it. The Bank invents nothing.
        Column(modifier = Modifier.fillMaxWidth()) {
            SocketRow(lit = 0)
            Spacer(Modifier.height(16.dp))
            Text(
                "The stone is unlit.",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "No address has been planted. The Bank watches nothing, and says so.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(16.dp))
            BankSplitSection(splitReading, onSplitRetry)
        }
        return
    }
    if (!view.readable) {
        Column(modifier = Modifier.fillMaxWidth()) {
            SocketRow(lit = 0)
            Spacer(Modifier.height(16.dp))
            Text(
                "The stone is planted, but the watch cannot read the chain just now. The last good reading stands — never a guess.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(16.dp))
            BankSplitSection(splitReading, onSplitRetry)
        }
        return
    }
    val litSockets = ((view.splitFraction ?: 0.0) * 33).toInt().coerceIn(0, 33)
    LazyColumn(modifier = Modifier.fillMaxSize()) {
        item {
            SocketRow(lit = litSockets)
            Spacer(Modifier.height(16.dp))
        }
        item {
            Text(
                "${view.btc?.let { "%.8f".format(it).trimEnd('0').trimEnd('.') } ?: "—"} Btc",
                style = MaterialTheme.typography.headlineSmall,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            view.balanceSats?.let {
                Text("$it sats", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            view.usdValue?.let {
                Text(
                    "≈ $%.2f".format(it) + if (view.usdStale || view.stale) "· as last read" else "",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            view.gifts?.let {
                Spacer(Modifier.height(8.dp))
                Text(
                    "Gifts: " + "●".repeat(it.coerceAtMost(33)) + if (it > 33) "+${it - 33}" else "",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
            if (view.multisigTrigger) {
                Spacer(Modifier.height(8.dp))
                Text(
                    "The multisig threshold stands reached.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
            view.address?.let {
                Spacer(Modifier.height(12.dp))
                Text(it, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
        }
        item {
            Spacer(Modifier.height(16.dp))
            BankSplitSection(splitReading, onSplitRetry)
        }
    }
}

/* ------------------------------ The Split ------------------------------ */

/** One door's share in plain words: a percent as a count of
 *  every 100 (10.0 stands as 10). */
private fun doorShare(pct: Double): String =
    if (pct % 1.0 == 0.0) pct.toInt().toString() else "%.1f".format(pct)

/** The dust standing in plain words: a counting threshold mark,
 *  never a door out — the Split counts; it does not move money. */
private fun dustWords(status: String): String = when (status) {
    "ready_lightning" ->
        "Dust: past the Lightning counting threshold — a counting mark only; nothing moves."
    "ready_onchain" ->
        "Dust: past the chain counting threshold — a counting mark only; nothing moves."
    "unvalued" ->
        "Dust: unvalued — no price stands to count it against just now, so it waits."
    else ->
        "Dust: waiting — below the counting thresholds, still adding up on paper."
}

@Composable
private fun BankSplitSection(reading: Reading<SplitView>, onRetry: () -> Unit) {
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> Column(modifier = Modifier.fillMaxWidth()) {
            Hairline()
            Spacer(Modifier.height(16.dp))
            Text(
                "The split",
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "The Split could not be read just now.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(state.reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            Spacer(Modifier.height(12.dp))
            MacksieButton(onClick = onRetry) { Text("↻ Try again") }
        }
        is Reading.InHand -> SplitPanel(state.value)
    }
}

@Composable
private fun SplitPanel(view: SplitView) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Hairline()
        Spacer(Modifier.height(16.dp))
        Text(
            "The split",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "The kingdom's gift pot is divided on paper by a public rule — counted, never hidden.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        if (view.daysDivided == 0) {
            Text(
                "No gift days counted yet. The pot has not been divided on any day so far, and no share stands counted.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        } else {
            val era = view.era
            if (era != null) {
                val eraName = era.name.replaceFirstChar { it.uppercase() }
                Text(
                    "Era of $eraName — Founder ${doorShare(era.founderPct)} · Commons ${doorShare(era.commonsPct)} · Members ${doorShare(era.membersPct)} of every 100",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
            }
            Text(
                "Gift days counted: ${view.daysDivided}",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "Counted in: ${view.totals.inflowSats} sats",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            Text(
                "Commons reserve: ${view.commons.reserveSats} sats" +
                    (view.commons.reserveUsd?.let { "· ≈ $%.2f".format(it) } ?: "") +
                    "of a $%.2f cap".format(view.commons.targetUsd),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(16.dp))
            Hairline()
            Spacer(Modifier.height(12.dp))
            Text(
                "My share — counted",
                style = MaterialTheme.typography.titleSmall,
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                "Citizenship: ${view.mine.citizenshipSats} sats",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "Standing: ${view.mine.standingSats} sats",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                "Total counted: ${view.mine.totalSats} sats" +
                    (view.mine.totalUsd?.let { "· ≈ $%.2f".format(it) } ?: ""),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
            Text(
                dustWords(view.mine.status),
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(16.dp))
        Hairline()
        Spacer(Modifier.height(12.dp))
        Text(
            view.settlement.words,
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
    }
}

/** The 33 sockets of the Bank stone, [lit] of them lit. */
@Composable
private fun SocketRow(lit: Int) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        for (rowIndex in 0 until 3) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                for (colIndex in 0 until 11) {
                    val index = rowIndex * 11 + colIndex
                    Box(
                        modifier = Modifier
                            .size(14.dp)
                            .clip(CircleShape)
                            .background(
                                if (index < lit) GoldBright else LineTone.copy(alpha = 0.6f),
                            ),
                    )
                }
            }
        }
    }
}

/* -------------------------------- Boards ------------------------------- */

@Composable
private fun BoardsRoom(
    repository: EntranceRepository,
    trollRepository: TrollRepository? = null,
    trollKeyName: String? = null,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<Reading<List<PublicBoard>>>(Reading.OnTheRoad) }
    var openBoardId by remember { mutableStateOf<String?>(null) }
    LaunchedEffect(attempt) {
        reading = Reading.OnTheRoad
        reading = runCatching { repository.boards() }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "This list could not be loaded. Check your connection and tap Try again.") },
        )
    }
    val boardId = openBoardId
    if (boardId != null) {
        BoardPostsView(repository, boardId, trollRepository, trollKeyName) { openBoardId = null }
        return
    }
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> RefusedPanel(state.reason) { attempt++ }
        is Reading.InHand -> {
            if (state.value.isEmpty()) {
                Text(
                    "No boards stand yet. The shelf is empty, and says so.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(state.value, key = { it.id }) { board ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { openBoardId = board.id }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                (if (board.live) "● " else "◔ ") + board.title,
                                style = MaterialTheme.typography.titleMedium,
                                color = if (board.live) GoldBright else GoldPale,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                "kept by ${board.host}",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            if (board.about.isNotBlank()) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    board.about,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = VioletPale,
                                )
                            }
                            if (!board.live) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    "●".repeat(board.streak.coerceAtMost(board.streakGoal)) +
                                        "○".repeat((board.streakGoal - board.streak).coerceAtLeast(0)),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                            }
                        }
                        Hairline()
                    }
                }
            }
        }
    }
}

@Composable
private fun BoardPostsView(
    repository: EntranceRepository,
    boardId: String,
    trollRepository: TrollRepository? = null,
    trollKeyName: String? = null,
    onBackToShelf: () -> Unit,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<Reading<PublicBoardPosts>>(Reading.OnTheRoad) }
    LaunchedEffect(boardId, attempt) {
        reading = Reading.OnTheRoad
        reading = runCatching { repository.boardPosts(boardId) }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "That board could not be loaded. Check your connection and tap Try again.") },
        )
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        MacksieTextButton(onClick = onBackToShelf) { Text("Back") }
        Spacer(Modifier.height(8.dp))
        when (val state = reading) {
            Reading.OnTheRoad -> OnTheRoadNote()
            is Reading.Refused -> RefusedPanel(state.reason) { attempt++ }
            is Reading.InHand -> {
                Text(
                    state.value.board.title,
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
                PostList(
                    posts = state.value.posts,
                    emptyNote = "Nothing has been placed on this board yet.",
                    trollRepository = trollRepository,
                    ownName = trollKeyName,
                )
            }
        }
    }
}

/* ------------------------------ Post walls ----------------------------- */

@Composable
private fun PostsRoom(
    emptyNote: String,
    trollRepository: TrollRepository? = null,
    ownName: String? = null,
    playerHost: com.macksie.app.player.PlayerHost? = null,
    repository: EntranceRepository? = null,
    load: suspend () -> List<PublicPost>,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<Reading<List<PublicPost>>>(Reading.OnTheRoad) }
    LaunchedEffect(attempt) {
        reading = Reading.OnTheRoad
        reading = runCatching { load() }.fold(
            onSuccess = { Reading.InHand(it) },
            onFailure = { Reading.Refused(it.message ?: "The wall could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        Reading.OnTheRoad -> OnTheRoadNote()
        is Reading.Refused -> RefusedPanel(state.reason) { attempt++ }
        is Reading.InHand -> PostList(
            posts = state.value,
            emptyNote = emptyNote,
            trollRepository = trollRepository,
            ownName = ownName,
            playerHost = playerHost,
            repository = repository,
        )
    }
}

@Composable
fun PostList(
    posts: List<PublicPost>,
    emptyNote: String,
    trollRepository: TrollRepository? = null,
    ownName: String? = null,
    playerHost: com.macksie.app.player.PlayerHost? = null,
    repository: EntranceRepository? = null,
) {
    if (posts.isEmpty()) {
        Text(emptyNote, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        return
    }
    LazyColumn(modifier = Modifier.fillMaxSize()) {
        items(posts, key = { it.id }) { post ->
            PostRow(
                post = post,
                trollRepository = trollRepository,
                ownName = ownName,
                playerHost = playerHost,
                repository = repository,
            )
        }
    }
}

/** One post on a wall. With a troll key held ([trollRepository]
 *  given) and the post another mask's, the mark row stands under
 *  it: the three marks of the settlement, and the flag with its
 *  four grounds in signs (≋ spam, ✷ harassment, ⚖ illegal,
 *  ⋯ other — the website's own mapping). */
@Composable
fun PostRow(
    post: PublicPost,
    trollRepository: TrollRepository? = null,
    ownName: String? = null,
    playerHost: com.macksie.app.player.PlayerHost? = null,
    repository: EntranceRepository? = null,
) {
    Column(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 8.dp),
    ) {
        Row {
            Text(
                post.name,
                style = MaterialTheme.typography.titleSmall,
                color = GoldPale,
            )
            Spacer(Modifier.size(8.dp))
            Text(
                post.createdAt.take(10),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (post.text.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                post.text,
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        }
        if (post.mediaKind != null) {
            Spacer(Modifier.height(4.dp))
            val sign = when (post.mediaKind) {
                "audio" -> "♫"
                "video" -> "❧"
                else -> "▣"
            } + (post.durationSec?.let { "${it / 60}:${"%02d".format(it % 60)}" } ?: "")
            if (playerHost != null && repository != null && post.mediaUrl != null &&
                (post.mediaKind == "audio" || post.mediaKind == "video")
            ) {
                // Played where it stands (completion item (b)):
                // the stone sounds in the house player, through
                // the dock — never bounced out to another app.
                val mediaAddress = repository.absolute(post.mediaUrl)
                MacksieButton(onClick = {
                    playerHost.play(
                        address = mediaAddress,
                        title = post.text.ifBlank { post.name },
                        subtitle = post.name,
                        kind = if (post.mediaKind == "audio") {
                            com.macksie.app.player.PlayerHost.Kind.AUDIO
                        } else {
                            com.macksie.app.player.PlayerHost.Kind.VIDEO
                        },
                        live = false,
                    )
                }) { Text("▶ $sign Play") }
            } else {
                Text(
                    sign,
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
        }
        if (post.marksTotal > 0) {
            Spacer(Modifier.height(4.dp))
            Text(
                "●".repeat(post.marksTotal.coerceAtMost(33)),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
        if (trollRepository != null && ownName != null && post.name != ownName) {
            MarkRow(post, trollRepository)
        }
        Spacer(Modifier.height(8.dp))
        Hairline()
    }
}

/** The marks and the flag, for a key-holder meeting another's post.
 *  One mark per troll (changeable); a report is once, and three
 *  distinct reports hold the post — the server's word governs, and
 *  its refusals are shown, not hidden. */
@Composable
private fun MarkRow(post: PublicPost, trollRepository: TrollRepository) {
    val scope = rememberCoroutineScope()
    var marks by remember(post.id) { mutableStateOf(post.marksByKind) }
    var showReasons by remember(post.id) { mutableStateOf(false) }
    var reported by remember(post.id) { mutableStateOf(false) }
    var held by remember(post.id) { mutableStateOf(false) }
    var error by remember(post.id) { mutableStateOf<String?>(null) }
    Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
        for ((kind, sign, word) in listOf(
            Triple("blade", "⚔", "Blade"),
            Triple("candle", "🕯", "Candle"),
            Triple("skull", "💀", "Skull"),
        )) {
            MacksieTextButton(onClick = {
                scope.launch {
                    runCatching { trollRepository.mark(post.id, kind) }
                        .fold(
                            onSuccess = { marks = it.byKind; error = null },
                            onFailure = { error = it.message },
                        )
                }
            }) {
                val count = marks[kind] ?: 0
                Text(
                    "$sign $word" +
                        if (count > 0) " " + "●".repeat(count.coerceAtMost(33)) else "",
                )
            }
        }
        MacksieTextButton(onClick = { showReasons = !showReasons }) { Text("Report") }
    }
    if (showReasons && !reported) {
        Row(horizontalArrangement = Arrangement.spacedBy(4.dp)) {
            for ((reason, sign, word) in listOf(
                Triple("spam", "≋", "Spam"),
                Triple("harassment", "✷", "Harassment"),
                Triple("illegal", "⚖", "Illegal"),
                Triple("other", "⋯", "Other"),
            )) {
                MacksieTextButton(onClick = {
                    scope.launch {
                        runCatching { trollRepository.report(post.id, reason) }
                            .fold(
                                onSuccess = { held = it; reported = true; showReasons = false; error = null },
                                onFailure = { error = it.message },
                            )
                    }
                }) { Text("$sign $word") }
            }
        }
    }
    if (reported) {
        Text(
            if (held) "held by the reports" else "reported",
            style = MaterialTheme.typography.bodySmall,
            color = GoldBright,
        )
    }
    error?.let {
        Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
    }
}
