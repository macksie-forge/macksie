package com.macksie.app.ui.ivy
import com.macksie.app.ui.theme.MacksieEmptyState
import com.macksie.app.ui.theme.RoomKit
import com.macksie.app.ui.theme.RoomRow
import com.macksie.app.ui.theme.RoomPanel
import com.macksie.app.ui.theme.Space
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.content.ActivityNotFoundException
import android.content.Intent
import android.graphics.BitmapFactory
import android.media.MediaMetadataRetriever
import android.net.Uri
import android.provider.MediaStore
import android.provider.OpenableColumns
import android.view.ViewGroup
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.shape.RoundedCornerShape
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
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.pager.VerticalPager
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.runtime.snapshotFlow
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.content.FileProvider
import androidx.media3.ui.PlayerView
import com.macksie.app.ivy.IvyCapture
import com.macksie.app.ivy.IvyClip
import com.macksie.app.ivy.IvyComment
import com.macksie.app.ivy.IvyCreatorPage
import com.macksie.app.ivy.IvyFeedKind
import com.macksie.app.ivy.IvyFeedState
import com.macksie.app.ivy.IvyFollows
import com.macksie.app.ivy.IvyHeld
import com.macksie.app.ivy.IvyPreload
import com.macksie.app.ivy.IvyRepository
import com.macksie.app.ivy.IvyUpload
import com.macksie.app.player.PlayerHost
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.distinctUntilChanged
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import java.io.File
import java.net.HttpURLConnection
import java.net.URL

/**
 * The Ivy feed (Run #3, Lane 1b): short clips standing full-screen,
 * one at a time, swiped through vertically — the TikTok feel in
 * Macksie's own words and garden. The feeds are Following and
 * Latest only, newest first, exactly as the Core serves them:
 * there is no algorithm here, no ranking, and nothing counts a
 * member's attention. A like is a 👍 Rise through the Ten Marks.
 *
 * Playback rides the house player (PlayerHost): the settled clip
 * plays with the NEXT clip queued behind it in the player's own
 * playlist, which ExoPlayer buffers ahead — and the repository
 * also warms the next clip's head with one Range ask, the road
 * the Core's stream answers with 206. Sound: clips autoplay as
 * the platform norm the founder asked for; Android needs no
 * mute-until-interaction gate, so clips play with their sound,
 * and a tap pauses. (The desktop face mutes until first
 * interaction instead — its own platform's rule, noted there.)
 *
 * Creation picks a video from the device or films a new one:
 * the system camera app does the filming (Run #4, Lane 3) and
 * the captured clip joins the very same creation road as a
 * picked one. The filming itself is proven only on a real
 * phone — no camera stands in the lab.
 */
@Composable
fun IvyFeedScreen(
    repository: IvyRepository,
    playerHost: PlayerHost?,
    ownName: String?,
    onBack: () -> Unit,
) {
    var kind by remember { mutableStateOf(IvyFeedKind.FOLLOWING) }
    val feedState = remember(kind) { IvyFeedState() }
    var items by remember(kind) { mutableStateOf<List<IvyClip>>(emptyList()) }
    var loading by remember(kind) { mutableStateOf(true) }
    var loadingMore by remember(kind) { mutableStateOf(false) }
    var error by remember(kind) { mutableStateOf<String?>(null) }
    var attempt by remember(kind) { mutableIntStateOf(0) }
    var follows by remember { mutableStateOf<List<String>>(emptyList()) }
    var commentsFor by remember { mutableStateOf<IvyClip?>(null) }
    var creatorFor by remember { mutableStateOf<String?>(null) }
    var creating by remember { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    fun syncItems() { items = feedState.items }

    LaunchedEffect(kind, attempt) {
        loading = true
        error = null
        feedState.reset()
        runCatching {
            val page = repository.feed(kind, null)
            feedState.applyPage(page, null)
            follows = runCatching { repository.follows() }.getOrDefault(follows)
        }.fold(
            onSuccess = { syncItems() },
            onFailure = { error = it.message ?: "The Ivy could not be read." },
        )
        loading = false
    }

    fun loadMore() {
        if (loadingMore || !feedState.hasMore) return
        loadingMore = true
        scope.launch {
            runCatching {
                val cursor = feedState.nextCursor
                val page = repository.feed(kind, cursor)
                feedState.applyPage(page, cursor)
            }.onSuccess { syncItems() }
            loadingMore = false
        }
    }

    Column(modifier = Modifier.fillMaxSize()) {
        Row(modifier = Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
            MacksieTextButton(onClick = onBack) { Text("The ivy") }
            Spacer(Modifier.weight(1f))
            MacksieTextButton(onClick = { creating = true }) { Text("＋ Add a clip") }
        }
        // The feed switcher: Following first, then Latest — the only
        // two feeds there are, in the order both faces speak them.
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            for (choice in IvyFeedKind.entries) {
                if (kind == choice) {
                    MacksieButton(onClick = { kind = choice }) { Text(choice.label) }
                } else {
                    MacksieSecondaryButton(onClick = { kind = choice }) { Text(choice.label) }
                }
            }
        }
        Spacer(Modifier.height(8.dp))

        when {
            creating -> IvyCreatePanel(
                repository = repository,
                onDone = { creating = false; attempt++ },
                onCancel = { creating = false },
            )
            creatorFor != null -> IvyCreatorPanel(
                repository = repository,
                creator = creatorFor!!,
                follows = follows,
                ownName = ownName,
                onFollowsChange = { follows = it },
                onBack = { creatorFor = null },
            )
            loading -> Text(
                "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            error != null -> Column {
                Text(
                    "The Ivy stands dim just now.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Text(error!!, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { attempt++ }) { Text("↻ Try again") }
            }
            items.isEmpty() -> MacksieEmptyState(
                sentence = if (kind == IvyFeedKind.FOLLOWING) {
                    "Nothing here yet. Follow a creator, and their new clips will stand here, newest first."
                } else {
                    "Nothing climbs the Ivy yet. Add the first clip."
                },
            )
            else -> IvyPager(
                repository = repository,
                playerHost = playerHost,
                items = items,
                feedState = feedState,
                onNearEnd = { loadMore() },
                onRise = { clip ->
                    feedState.optimisticRise(clip.videoId)
                    syncItems()
                    scope.launch {
                        runCatching { repository.like(clip.videoId) }.fold(
                            onSuccess = { feedState.applyLikeResult(clip.videoId, it) },
                            onFailure = { /* the Core's counts stand; resync on next page */ },
                        )
                        syncItems()
                    }
                },
                onComments = { commentsFor = it },
                onCreator = { creatorFor = it },
            )
        }
    }

    if (commentsFor != null) {
        IvyCommentsPanel(
            repository = repository,
            clip = commentsFor!!,
            ownName = ownName,
            onPosted = { feedState.noteCommentPosted(commentsFor!!.videoId); syncItems() },
            onClose = { commentsFor = null },
        )
    }
}

@Composable
private fun IvyPager(
    repository: IvyRepository,
    playerHost: PlayerHost?,
    items: List<IvyClip>,
    feedState: IvyFeedState,
    onNearEnd: () -> Unit,
    onRise: (IvyClip) -> Unit,
    onComments: (IvyClip) -> Unit,
    onCreator: (String) -> Unit,
) {
    val pagerState = rememberPagerState(pageCount = { items.size })
    val scope = rememberCoroutineScope()
    var currentPage by remember { mutableIntStateOf(0) }
    var lastPlayedKey by remember { mutableStateOf<String?>(null) }
    val hostState by (playerHost?.state?.collectAsState()
        ?: remember { mutableStateOf(PlayerHost.UiState()) })

    LaunchedEffect(pagerState) {
        snapshotFlow { pagerState.settledPage }.distinctUntilChanged().collect { page ->
            currentPage = page
            if (feedState.shouldLoadMore(page)) onNearEnd()
        }
    }

    // Play the settled clip with the next one queued behind it, and
    // warm the next clip's head with one Range ask (206 road).
    LaunchedEffect(currentPage, items) {
        val clip = items.getOrNull(currentPage) ?: return@LaunchedEffect
        val key = "${clip.videoId}@$currentPage"
        if (playerHost != null && key != lastPlayedKey) {
            lastPlayedKey = key
            val window = IvyPreload.window(items, currentPage)
            playerHost.playClip(
                address = repository.streamUrl(window[0].videoId),
                nextAddress = window.getOrNull(1)?.let { repository.streamUrl(it.videoId) },
                title = clip.title,
                subtitle = clip.authorIdentity,
            )
        }
        IvyPreload.prefetchTarget(items, currentPage)?.let { next ->
            scope.launch { repository.prefetchHead(next.videoId) }
        }
    }

    VerticalPager(
        state = pagerState,
        beyondViewportPageCount = 1,
        modifier = Modifier.fillMaxSize(),
    ) { page ->
        val clip = items[page]
        Box(
            modifier = Modifier
                .fillMaxSize()
                .background(Color.Black),
        ) {
            if (page == currentPage && playerHost != null) {
                AndroidView(
                    factory = { context ->
                        PlayerView(context).apply {
                            layoutParams = ViewGroup.LayoutParams(
                                ViewGroup.LayoutParams.MATCH_PARENT,
                                ViewGroup.LayoutParams.MATCH_PARENT,
                            )
                            useController = false
                            this.player = playerHost.player
                        }
                    },
                    update = { view -> if (view.player != playerHost.player) view.player = playerHost.player },
                    onRelease = { view -> view.player = null },
                    modifier = Modifier
                        .fillMaxSize()
                        .clickable { playerHost.toggle() },
                )
            } else {
                IvyCoverImage(repository.coverUrl(clip.videoId), clip.coverFileName != null)
                Box(
                    modifier = Modifier
                        .fillMaxSize()
                        .clickable {
                            scope.launch { pagerState.animateScrollToPage(page) }
                        },
                )
            }
            // Caption + creator, overlaid at the foot of the clip.
            Column(
                modifier = Modifier
                    .align(Alignment.BottomStart)
                    .fillMaxWidth()
                    .padding(start = 16.dp, end = 88.dp, bottom = 24.dp),
            ) {
                Text(
                    clip.authorIdentity,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldBright,
                    modifier = Modifier.clickable { onCreator(clip.authorIdentity) },
                )
                Text(
                    clip.caption,
                    style = MaterialTheme.typography.bodyLarge,
                    color = Color.White,
                )
                if (page == currentPage && playerHost != null && !hostState.playing && hostState.now != null) {
                    Text(
                        "Paused — tap the clip to play",
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldPale,
                    )
                }
            }
            // The hands, standing at the right edge: Rise and comments.
            Column(
                modifier = Modifier
                    .align(Alignment.BottomEnd)
                    .padding(end = 12.dp, bottom = 24.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(12.dp),
            ) {
                val risen = clip.videoId in feedState.risen
                MacksieButton(onClick = { onRise(clip) }) {
                    Text(if (risen) "Risen · ${clip.markCounts.rise}" else "Rise · ${clip.markCounts.rise}")
                }
                MacksieSecondaryButton(onClick = { onComments(clip) }) {
                    Text("${clip.commentCount}")
                }
                MacksieSecondaryButton(onClick = { onCreator(clip.authorIdentity) }) {
                    Text("Creator")
                }
            }
        }
    }
}

/** A clip's cover frame, read from the Core's cover road. A clip
 *  with no cover, or a cover that will not load, stands as a plain
 *  dark panel — never a fake picture. */
@Composable
private fun IvyCoverImage(url: String, hasCover: Boolean) {
    if (!hasCover) return
    var bitmap by remember(url) { mutableStateOf<android.graphics.Bitmap?>(null) }
    LaunchedEffect(url) {
        bitmap = withContext(Dispatchers.IO) {
            runCatching {
                val connection = URL(url).openConnection() as HttpURLConnection
                connection.connectTimeout = 5_000
                connection.readTimeout = 5_000
                connection.inputStream.use { BitmapFactory.decodeStream(it) }
            }.getOrNull()
        }
    }
    val image = bitmap ?: return
    androidx.compose.foundation.Image(
        bitmap = image.asImageBitmap(),
        contentDescription = "The clip's cover frame",
        contentScale = ContentScale.Crop,
        modifier = Modifier.fillMaxSize(),
    )
}

/** The comments sheet: the clip's thread, and a box to add a word. */
@Composable
private fun IvyCommentsPanel(
    repository: IvyRepository,
    clip: IvyClip,
    ownName: String?,
    onPosted: () -> Unit,
    onClose: () -> Unit,
) {
    var comments by remember(clip.videoId) { mutableStateOf<List<IvyComment>?>(null) }
    var error by remember(clip.videoId) { mutableStateOf<String?>(null) }
    var draft by remember(clip.videoId) { mutableStateOf("") }
    var posting by remember(clip.videoId) { mutableStateOf(false) }
    var note by remember(clip.videoId) { mutableStateOf<String?>(null) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(clip.videoId) {
        runCatching { repository.comments(clip.videoId) }.fold(
            onSuccess = { comments = it },
            onFailure = { error = it.message ?: "The comments could not be read." },
        )
    }

    // The owner's release valve (Run #9, Lane C): on your own clip,
    // the comments moderation held back wait here for your word.
    var held by remember(clip.videoId) { mutableStateOf<List<IvyComment>>(emptyList()) }
    val canReviewHeld = IvyHeld.canReview(clip, ownName)
    LaunchedEffect(clip.videoId, canReviewHeld) {
        if (canReviewHeld) {
            runCatching { repository.heldComments(clip.videoId) }
                .onSuccess { held = it }
        }
    }

    Box(
        modifier = Modifier
            .fillMaxSize()
            .background(Color(0xCC000000)),
    ) {
        Column(
            modifier = Modifier
                .align(Alignment.BottomCenter)
                .fillMaxWidth()
                .background(
                    MaterialTheme.colorScheme.surface,
                    RoundedCornerShape(topStart = RoomKit.TILE_RADIUS_DP.dp, topEnd = RoomKit.TILE_RADIUS_DP.dp),
                )
                .padding(Space.s4),
        ) {
            Row(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Comments",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                    modifier = Modifier.weight(1f),
                )
                MacksieTextButton(onClick = onClose) { Text("Close") }
            }
            when {
                error != null -> Text(error!!, color = VioletPale)
                comments == null -> Text("On the road…", color = VioletPale)
                comments!!.isEmpty() -> MacksieEmptyState(
                    sentence = "No words yet. Speak the first one.",
                    compact = true,
                )
                else -> LazyColumn(modifier = Modifier.height(240.dp)) {
                    items(comments!!, key = { it.commentId }) { comment ->
                        RoomRow {
                            Text(
                                comment.authorIdentity,
                                style = MaterialTheme.typography.labelMedium,
                                color = GoldBright,
                            )
                            Text(
                                if (comment.held) "${comment.body} (held for the Table)"
                                else comment.body,
                                style = MaterialTheme.typography.bodyMedium,
                            )
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,
                value = draft,
                onValueChange = { draft = it },
                label = "Add a comment",
                modifier = Modifier.fillMaxWidth(),
            )
            if (canReviewHeld && held.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                Text(
                    "Held comments — waiting for you",
                    style = MaterialTheme.typography.labelMedium,
                    color = GoldPale,
                )
                Text(
                    "Moderation held these words back. Release one to publish it on your clip, or refuse it to remove it.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                held.forEach { heldComment ->
                    RoomRow {
                        Text(
                            heldComment.authorIdentity,
                            style = MaterialTheme.typography.labelMedium,
                            color = GoldBright,
                        )
                        Text(heldComment.body, style = MaterialTheme.typography.bodyMedium)
                        Row {
                            MacksieButton(onClick = {
                                scope.launch {
                                    runCatching {
                                        repository.placeHeldComment(clip.videoId, heldComment.commentId, true)
                                    }.fold(
                                        onSuccess = { placed ->
                                            held = held.filterNot { it.commentId == heldComment.commentId }
                                            comments = (comments ?: emptyList()) + placed
                                            note = "Released — the comment stands on your clip."
                                        },
                                        onFailure = { note = it.message ?: "That comment could not be released." },
                                    )
                                }
                            }) { Text("Release") }
                            MacksieSecondaryButton(onClick = {
                                scope.launch {
                                    runCatching {
                                        repository.placeHeldComment(clip.videoId, heldComment.commentId, false)
                                    }.fold(
                                        onSuccess = {
                                            held = held.filterNot { it.commentId == heldComment.commentId }
                                            note = "Refused — the comment is gone."
                                        },
                                        onFailure = { note = it.message ?: "That comment could not be refused." },
                                    )
                                }
                            }) { Text("Refuse") }
                        }
                    }
                }
            }
            if (note != null) {
                Text(note!!, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            MacksieButton(
                onClick = {
                    if (draft.isBlank() || posting) return@MacksieButton
                    posting = true
                    scope.launch {
                        runCatching { repository.postComment(clip.videoId, draft) }.fold(
                            onSuccess = {
                                comments = (comments ?: emptyList()) + it
                                draft = ""
                                note = "Your word stands on the clip."
                                onPosted()
                            },
                            onFailure = { note = it.message ?: "The comment would not stand." },
                        )
                        posting = false
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            ) { Text(if (posting) "Posting…" else "Post comment") }
        }
    }
}

/** A creator's page: their name, their follower count, the follow
 *  hand, and their clips — a tap on a clip returns to the feed's
 *  world by closing this page (the clips themselves play in the
 *  Latest feed, where they already stand in order). */
@Composable
private fun IvyCreatorPanel(
    repository: IvyRepository,
    creator: String,
    follows: List<String>,
    ownName: String?,
    onFollowsChange: (List<String>) -> Unit,
    onBack: () -> Unit,
) {
    var page by remember(creator) { mutableStateOf<IvyCreatorPage?>(null) }
    var error by remember(creator) { mutableStateOf<String?>(null) }
    var busy by remember(creator) { mutableStateOf(false) }
    val scope = rememberCoroutineScope()

    LaunchedEffect(creator) {
        runCatching { repository.creatorPage(creator, null) }.fold(
            onSuccess = { page = it },
            onFailure = { error = it.message ?: "The creator's page could not be read." },
        )
    }

    Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        MacksieTextButton(onClick = onBack) { Text("Back to the feed") }
        Text(creator, style = MaterialTheme.typography.headlineSmall, color = GoldBright)
        val following = IvyFollows.isFollowing(follows, creator)
        Text(
            when {
                page == null && error == null -> "On the road…"
                error != null -> error!!
                else -> "${page!!.followerCount} following · ${page!!.page.items.size} clips in hand"
            },
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        if (ownName != null && creator == ownName) {
            Text("This is your own page.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else {
            MacksieButton(
                onClick = {
                    if (busy) return@MacksieButton
                    busy = true
                    scope.launch {
                        runCatching {
                            if (following) repository.unfollow(creator)
                            else repository.follow(creator)
                        }.fold(
                            onSuccess = { onFollowsChange(it) },
                            onFailure = { error = it.message },
                        )
                        busy = false
                    }
                },
            ) { Text(if (following) "Unfollow" else "Follow") }
        }
        Spacer(Modifier.height(12.dp))
        Text(
            "Their clips, newest first. They play in the feed — Latest holds them all in this same order.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        page?.page?.items?.forEach { clip ->
            RoomRow {
                Text(clip.title, style = MaterialTheme.typography.titleSmall, color = GoldPale)
                Text(
                    "${clip.markCounts.rise} · ${clip.commentCount} · ${clip.durationSeconds}s",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }
    }
}

/** Creation: pick a video from the device or film a new one with
 *  the phone's camera app, give it a caption, pick a cover frame
 *  if you like, choose who may see it, and — for a public clip —
 *  speak the rights attestation. A filmed clip walks the exact
 *  same road as a picked one; capture is no shortcut around the
 *  audience choice, the attestation, or the upload guards. */
@Composable
private fun IvyCreatePanel(
    repository: IvyRepository,
    onDone: () -> Unit,
    onCancel: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var videoFile by remember { mutableStateOf<File?>(null) }
    var videoName by remember { mutableStateOf<String?>(null) }
    var durationSec by remember { mutableStateOf(0L) }
    var width by remember { mutableStateOf(0) }
    var height by remember { mutableStateOf(0) }
    var coverFile by remember { mutableStateOf<File?>(null) }
    var caption by remember { mutableStateOf("") }
    var audience by remember { mutableStateOf("private") }
    var attested by remember { mutableStateOf(false) }
    var busy by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    // The file the camera app is currently filming into, between
    // the launch and the result. Null whenever no filming stands.
    var pendingCapture by remember { mutableStateOf<File?>(null) }

    /** Bring a video file — picked or freshly filmed — into the
     *  panel's hand: measure it, then let it stand as the clip.
     *  Both roads in meet here, so a captured clip is shaped,
     *  checked, and uploaded exactly as a picked one is. */
    fun adoptVideo(file: File, name: String, setSource: (MediaMetadataRetriever) -> Unit) {
        val retriever = MediaMetadataRetriever()
        try {
            setSource(retriever)
            durationSec = (retriever.extractMetadata(
                MediaMetadataRetriever.METADATA_KEY_DURATION,
            )?.toLongOrNull() ?: 0L) / 1000
            width = retriever.extractMetadata(
                MediaMetadataRetriever.METADATA_KEY_VIDEO_WIDTH,
            )?.toIntOrNull() ?: 0
            height = retriever.extractMetadata(
                MediaMetadataRetriever.METADATA_KEY_VIDEO_HEIGHT,
            )?.toIntOrNull() ?: 0
        } finally {
            retriever.release()
        }
        videoFile = file
        videoName = name
    }

    val videoPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val name = displayName(context, uri) ?: "clip.mp4"
                val file = withContext(Dispatchers.IO) {
                    val target = File(context.cacheDir, "ivy-${System.currentTimeMillis()}-$name")
                    context.contentResolver.openInputStream(uri)?.use { input ->
                        target.outputStream().use { input.copyTo(it) }
                    } ?: throw IllegalStateException("That video could not be read.")
                    target
                }
                adoptVideo(file, name) { it.setDataSource(context, uri) }
            }.onFailure { note = it.message ?: "That video could not be read." }
        }
    }
    // Filming: the system camera app does the work and writes
    // into the pending capture file. Its result is read by
    // IvyCapture — success with real bytes joins creation here;
    // a cancellation or an empty return earns its plain words
    // and leaves nothing standing.
    val cameraCapture = rememberLauncherForActivityResult(
        ActivityResultContracts.CaptureVideo(),
    ) { success: Boolean ->
        val target = pendingCapture
        pendingCapture = null
        val outcome = IvyCapture.outcome(
            resultOk = success,
            fileName = target?.name,
            fileBytes = target?.length() ?: 0L,
        )
        when (outcome) {
            is IvyCapture.Outcome.Ready -> {
                val file = target!!
                runCatching {
                    adoptVideo(file, file.name) { it.setDataSource(file.absolutePath) }
                    note = null
                }.onFailure { note = it.message ?: "That video could not be read." }
            }
            else -> {
                // No clip stands: the shell file, if the camera
                // left one, goes away with the attempt.
                target?.delete()
                note = IvyCapture.noteFor(outcome)
            }
        }
    }

    /** Open the camera to film a new clip. When no camera app on
     *  this device answers the filming ask, the panel says so in
     *  plain words instead of opening nothing. */
    fun launchCamera() {
        if (Intent(MediaStore.ACTION_VIDEO_CAPTURE)
                .resolveActivity(context.packageManager) == null
        ) {
            note = IvyCapture.noteFor(IvyCapture.noCamera())
            return
        }
        val target = File(context.cacheDir, IvyCapture.fileName(System.currentTimeMillis()))
        val uri = FileProvider.getUriForFile(
            context, "${context.packageName}.fileprovider", target,
        )
        pendingCapture = target
        try {
            cameraCapture.launch(uri)
        } catch (e: ActivityNotFoundException) {
            pendingCapture = null
            note = IvyCapture.noteFor(IvyCapture.noCamera())
        }
    }

    val coverPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        scope.launch {
            runCatching {
                val name = displayName(context, uri) ?: "cover.jpg"
                coverFile = withContext(Dispatchers.IO) {
                    val target = File(context.cacheDir, "ivy-cover-${System.currentTimeMillis()}-$name")
                    context.contentResolver.openInputStream(uri)?.use { input ->
                        target.outputStream().use { input.copyTo(it) }
                    } ?: throw IllegalStateException("That picture could not be read.")
                    target
                }
            }.onFailure { note = it.message ?: "That picture could not be read." }
        }
    }

    Column(modifier = Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        RoomPanel {
            MacksieTextButton(onClick = onCancel) { Text("Back to the feed") }
            Text("Add a clip", style = MaterialTheme.typography.headlineSmall, color = GoldBright)
            Text(
                "Pick a video from this device, or film a new one — the phone's camera app does the filming, and the clip lands here on the same road in.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = { videoPicker.launch("video/*") }) {
                    Text(videoName ?: "Pick a video")
                }
                MacksieSecondaryButton(onClick = { launchCamera() }) {
                    Text("Film a clip")
                }
            }
            if (videoFile != null) {
                Text(
                    "${durationSec}s · ${width}×${height} · ${IvyUpload.formatForDuration(durationSec)}",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = { coverPicker.launch("image/*") }) {
                Text(coverFile?.name ?: "Pick a cover frame (optional)")
            }
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,
                value = caption,
                onValueChange = { caption = it },
                label = "Caption — the clip's title and words",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                if (audience == "private") {
                    MacksieButton(onClick = { audience = "private" }) { Text("Private") }
                } else {
                    MacksieSecondaryButton(onClick = { audience = "private" }) { Text("Private") }
                }
                if (audience == "public") {
                    MacksieButton(onClick = { audience = "public" }) { Text("Public") }
                } else {
                    MacksieSecondaryButton(onClick = { audience = "public" }) { Text("Public") }
                }
            }
            if (audience == "public") {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Checkbox(checked = attested, onCheckedChange = { attested = it })
                    Text(
                        "I have the rights or permission to share this video publicly.",
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
            if (note != null) {
                Text(note!!, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            Spacer(Modifier.height(8.dp))
            MacksieButton(
                onClick = {
                    val file = videoFile
                    if (file == null || busy) {
                        note = "Pick a video first."
                        return@MacksieButton
                    }
                    val problem = IvyUpload.problem(
                        caption, file.name, file.length(), durationSec, audience, attested,
                    )
                    if (problem != null) {
                        note = problem
                        return@MacksieButton
                    }
                    busy = true
                    note = "Uploading…"
                    scope.launch {
                        runCatching {
                            repository.upload(
                                title = caption.trim(),
                                description = "",
                                durationSeconds = durationSec,
                                audience = audience,
                                rightsAttested = attested,
                                file = file,
                                width = width,
                                height = height,
                                cover = coverFile,
                            )
                        }.fold(
                            onSuccess = {
                                note = if (audience == "public") {
                                    "Your clip stands on the Ivy."
                                } else {
                                    "Your clip is kept private in your Ivy."
                                }
                                busy = false
                                onDone()
                            },
                            onFailure = {
                                note = it.message ?: "The upload would not stand."
                                busy = false
                            },
                        )
                    }
                },
                modifier = Modifier.fillMaxWidth(),
            ) { Text(if (busy) "Uploading…" else "Upload clip") }
        }
    }
}

private fun displayName(context: android.content.Context, uri: Uri): String? {
    var name: String? = null
    context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
        val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
        if (index >= 0 && cursor.moveToFirst()) name = cursor.getString(index)
    }
    return name
}
