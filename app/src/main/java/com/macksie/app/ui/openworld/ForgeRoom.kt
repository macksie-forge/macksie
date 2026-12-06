package com.macksie.app.ui.openworld
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton

import androidx.compose.foundation.clickable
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
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.porch.ForgeDiff
import com.macksie.app.porch.ForgeFile
import com.macksie.app.porch.ForgeMilestone
import com.macksie.app.porch.ForgeMoment
import com.macksie.app.porch.ForgeTimeline
import com.macksie.app.porch.ForgeTree
import com.macksie.app.porch.ForgeWorld
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

/**
 * The Forge window (APP-OPEN-WORLD.md Slice 5): space 17's public
 * face — Macksie's own git hosting, read-only, for anyone holding
 * any key or none. In plain words (run 16 — the Forge is git
 * hosting on every surface, so this face says so): a PROJECT is a
 * repository, a BRANCH is one line of its history, a CHANGE is a
 * commit — its message, its diff, its files, and any file read as
 * it stood at that change. The window only looks; nothing here
 * can be changed, and the copy never claims the makings were
 * made by anything but hands.
 *
 * A project the window cannot read stands dim with its reason,
 * the porch's law in every room. An empty project says it is
 * empty.
 */

/** A reading: still on the road, in hand, or refused. */
private sealed interface ForgeReading<out T> {
    data object OnTheRoad : ForgeReading<Nothing>
    data class InHand<T>(val value: T) : ForgeReading<T>
    data class Refused(val reason: String) : ForgeReading<Nothing>
}

/** Where the window stands. */
private sealed interface ForgeStep {
    data object Worlds : ForgeStep
    data class World(val slug: String) : ForgeStep
    data class Moment(val slug: String, val sha: String) : ForgeStep
    data class Tree(val slug: String, val sha: String, val path: String) : ForgeStep
    data class FileAt(val slug: String, val sha: String, val path: String) : ForgeStep
}

private fun forgeDay(ms: Long): String =
    SimpleDateFormat("yyyy-MM-dd", Locale.US).format(Date(ms))

private fun shortSha(sha: String): String = sha.take(10)

@Composable
fun ForgeRoom(repository: EntranceRepository) {
    var stack by remember { mutableStateOf<List<ForgeStep>>(listOf(ForgeStep.Worlds)) }
    val step = stack.last()
    val push: (ForgeStep) -> Unit = { stack = stack + it }
    val pop: () -> Unit = { if (stack.size > 1) stack = stack.dropLast(1) }

    Column(modifier = Modifier.fillMaxWidth()) {
        if (stack.size > 1) {
            MacksieTextButton(onClick = pop) { Text("‹ BACK") }
            Spacer(Modifier.height(4.dp))
        }
        when (step) {
            ForgeStep.Worlds -> ForgeWorlds(repository) { push(ForgeStep.World(it.slug)) }
            is ForgeStep.World -> ForgeWorldView(repository, step.slug) { sha ->
                push(ForgeStep.Moment(step.slug, sha))
            }
            is ForgeStep.Moment -> ForgeMomentView(
                repository, step.slug, step.sha,
                onTree = { push(ForgeStep.Tree(step.slug, step.sha, "")) },
            )
            is ForgeStep.Tree -> ForgeTreeView(
                repository, step.slug, step.sha, step.path,
                onDescend = { name ->
                    push(
                        ForgeStep.Tree(
                            step.slug, step.sha,
                            if (step.path.isEmpty()) name else "${step.path}/$name",
                        ),
                    )
                },
                onFile = { name ->
                    push(
                        ForgeStep.FileAt(
                            step.slug, step.sha,
                            if (step.path.isEmpty()) name else "${step.path}/$name",
                        ),
                    )
                },
            )
            is ForgeStep.FileAt -> ForgeFileView(repository, step.slug, step.sha, step.path)
        }
    }
}

@Composable
private fun ForgeDimNote(reason: String, onRetry: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            "This pane stands dim just now.",
            style = MaterialTheme.typography.titleMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onRetry) { Text("↻ Try again") }
    }
}

/* -------------------------------- Worlds ------------------------------- */

@Composable
private fun ForgeWorlds(
    repository: EntranceRepository,
    onWorld: (ForgeWorld) -> Unit,
) {
    var attempt by remember { mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<ForgeReading<List<ForgeWorld>>>(ForgeReading.OnTheRoad) }
    LaunchedEffect(attempt) {
        reading = ForgeReading.OnTheRoad
        reading = runCatching { repository.forgeWorlds() }.fold(
            onSuccess = { ForgeReading.InHand(it) },
            onFailure = { ForgeReading.Refused(it.message ?: "Your projects could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        ForgeReading.OnTheRoad ->
            Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        is ForgeReading.Refused -> ForgeDimNote(state.reason) { attempt++ }
        is ForgeReading.InHand -> {
            if (state.value.isEmpty()) {
                Text(
                    "No projects stand here yet.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                LazyColumn(modifier = Modifier.fillMaxSize()) {
                    items(state.value, key = { it.slug }) { world ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { onWorld(world) }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                world.slug,
                                style = MaterialTheme.typography.titleMedium,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                if (world.empty) {
                                    "An empty project — no files yet."
                                } else {
                                    "at ${world.head?.let { shortSha(it) } ?: "—"}"
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                    }
                }
            }
        }
    }
}

/* ------------------------- Project: branches ------------------------- */

private data class ForgeWorldFacts(
    val timelines: List<ForgeTimeline>,
    val defaultBranch: String?,
    val empty: Boolean,
    val milestones: List<ForgeMilestone>,
)

@Composable
private fun ForgeWorldView(
    repository: EntranceRepository,
    slug: String,
    onMoment: (String) -> Unit,
) {
    var attempt by remember(slug) { mutableIntStateOf(0) }
    var reading by remember(slug) { mutableStateOf<ForgeReading<ForgeWorldFacts>>(ForgeReading.OnTheRoad) }
    LaunchedEffect(slug, attempt) {
        reading = ForgeReading.OnTheRoad
        reading = runCatching {
            val timelines = repository.forgeTimelines(slug)
            val milestones = runCatching { repository.forgeMilestones(slug) }
                .getOrDefault(emptyList())
            ForgeWorldFacts(
                timelines = timelines.timelines,
                defaultBranch = timelines.defaultBranch,
                empty = timelines.empty,
                milestones = milestones,
            )
        }.fold(
            onSuccess = { ForgeReading.InHand(it) },
            onFailure = { ForgeReading.Refused(it.message ?: "That project could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        ForgeReading.OnTheRoad ->
            Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        is ForgeReading.Refused -> ForgeDimNote(state.reason) { attempt++ }
        is ForgeReading.InHand -> {
            val facts = state.value
            if (facts.empty || facts.timelines.isEmpty()) {
                Text(
                    "This project is empty — no files yet.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                return
            }
            var chosen by remember(slug) {
                mutableStateOf(
                    facts.timelines.firstOrNull { it.current }?.name
                        ?: facts.defaultBranch
                        ?: facts.timelines.first().name,
                )
            }
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                item {
                    Text(
                        slug,
                        style = MaterialTheme.typography.titleLarge,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(8.dp))
                }
                items(facts.timelines, key = { it.name }) { timeline ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { chosen = timeline.name }
                            .padding(vertical = 6.dp),
                    ) {
                        Text(
                            (if (timeline.name == chosen) "● " else "○ ") + timeline.name +
                                (if (timeline.isDefault) " · the default branch" else "") +
                                (if (timeline.current) " · current" else ""),
                            style = MaterialTheme.typography.titleSmall,
                            color = if (timeline.name == chosen) GoldBright else GoldPale,
                        )
                        val drift = listOfNotNull(
                            timeline.ahead?.let { "$it ahead" },
                            timeline.behind?.let { "$it behind" },
                        ).joinToString(" · ")
                        Text(
                            listOfNotNull(
                                timeline.head?.let { shortSha(it) },
                                forgeDay(timeline.lastCommitAt),
                                drift.ifBlank { null },
                            ).joinToString(" · "),
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                }
                if (facts.milestones.isNotEmpty()) {
                    item {
                        Spacer(Modifier.height(12.dp))
                        Text(
                            "MILESTONES",
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(4.dp))
                    }
                    items(facts.milestones, key = { it.name }) { milestone ->
                        Column(modifier = Modifier.padding(vertical = 4.dp)) {
                            Text(
                                milestone.name,
                                style = MaterialTheme.typography.titleSmall,
                                color = GoldPale,
                            )
                            val sub = listOfNotNull(
                                milestone.createdAt?.let { forgeDay(it) },
                                milestone.note.ifBlank { null },
                            ).joinToString(" · ")
                            if (sub.isNotBlank()) {
                                Text(
                                    sub,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        }
                    }
                }
                item {
                    Spacer(Modifier.height(12.dp))
                    Text(
                        "CHANGES",
                        style = MaterialTheme.typography.titleSmall,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(4.dp))
                }
                item {
                    ForgeMoments(repository, slug, chosen, onMoment)
                }
            }
        }
    }
}

/* ------------------------------- Changes ------------------------------- */

@Composable
private fun ForgeMoments(
    repository: EntranceRepository,
    slug: String,
    timeline: String,
    onMoment: (String) -> Unit,
) {
    var moments by remember(slug, timeline) { mutableStateOf<List<ForgeMoment>>(emptyList()) }
    var hasMore by remember(slug, timeline) { mutableStateOf(false) }
    var failure by remember(slug, timeline) { mutableStateOf<String?>(null) }
    var loading by remember(slug, timeline) { mutableStateOf(false) }
    var page by remember(slug, timeline) { mutableIntStateOf(0) }
    LaunchedEffect(slug, timeline, page) {
        loading = true
        runCatching { repository.forgeMoments(slug, timeline, limit = 30, offset = page * 30) }
            .fold(
                onSuccess = { result ->
                    moments = if (page == 0) result.moments else moments + result.moments
                    hasMore = result.hasMore
                    failure = null
                },
                onFailure = { if (page == 0) failure = it.message ?: "Those changes could not be read." },
            )
        loading = false
    }
    Column(modifier = Modifier.fillMaxWidth()) {
        val reason = failure
        if (reason != null) {
            Text(reason, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else if (moments.isEmpty() && !loading) {
            Text(
                "No changes on this branch yet.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
        if (reason == null) {
            for (moment in moments) {
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onMoment(moment.sha) }
                    .padding(vertical = 6.dp),
            ) {
                Text(
                    moment.subject.ifBlank { "(a change with no message)" },
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldPale,
                )
                Spacer(Modifier.height(2.dp))
                Text(
                    listOfNotNull(
                        shortSha(moment.sha),
                        moment.author.ifBlank { null },
                        forgeDay(moment.authorAt),
                    ).joinToString(" · "),
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            }
            if (loading) {
                Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            } else if (hasMore) {
                MacksieTextButton(onClick = { page++ }) { Text("MORE CHANGES") }
            }
        }
    }
}

/* ------------------------------ A change ------------------------------- */

@Composable
private fun ForgeMomentView(
    repository: EntranceRepository,
    slug: String,
    sha: String,
    onTree: () -> Unit,
) {
    var attempt by remember(slug, sha) { mutableIntStateOf(0) }
    var reading by remember(slug, sha) { mutableStateOf<ForgeReading<ForgeMoment>>(ForgeReading.OnTheRoad) }
    var diff by remember(slug, sha) { mutableStateOf<ForgeReading<ForgeDiff>?>(null) }
    LaunchedEffect(slug, sha, attempt) {
        reading = ForgeReading.OnTheRoad
        reading = runCatching { repository.forgeMoment(slug, sha) }.fold(
            onSuccess = { ForgeReading.InHand(it) },
            onFailure = { ForgeReading.Refused(it.message ?: "That change could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        ForgeReading.OnTheRoad ->
            Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        is ForgeReading.Refused -> ForgeDimNote(state.reason) { attempt++ }
        is ForgeReading.InHand -> {
            val moment = state.value
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                item {
                    Text(
                        moment.subject.ifBlank { "(a change with no message)" },
                        style = MaterialTheme.typography.titleLarge,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        listOfNotNull(
                            shortSha(moment.sha),
                            moment.author.ifBlank { null },
                            forgeDay(moment.authorAt),
                        ).joinToString(" · "),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    if (moment.body.isNotBlank()) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            moment.body,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    Row {
                        MacksieButton(onClick = onTree) { Text("THE FILES") }
                        Spacer(Modifier.size(12.dp))
                        MacksieButton(onClick = {
                            if (diff == null) {
                                diff = ForgeReading.OnTheRoad
                            }
                        }) { Text("THE CHANGE") }
                    }
                    Spacer(Modifier.height(12.dp))
                }
                when (val diffState = diff) {
                    null -> Unit
                    ForgeReading.OnTheRoad -> item {
                        LaunchedEffect(slug, sha) {
                            diff = runCatching { repository.forgeDiff(slug, sha) }.fold(
                                onSuccess = { ForgeReading.InHand(it) },
                                onFailure = {
                                    ForgeReading.Refused(it.message ?: "That change could not be loaded. Check your connection and tap Try again.")
                                },
                            )
                        }
                        Text(
                            "On the road…",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                    is ForgeReading.Refused -> item { ForgeDimNote(diffState.reason) { diff = null } }
                    is ForgeReading.InHand -> {
                        val change = diffState.value
                        if (change.note != null) {
                            item {
                                Text(
                                    change.note,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                                Spacer(Modifier.height(8.dp))
                            }
                        }
                        item {
                            Text(
                                change.diff.ifBlank { "This change altered no files." },
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                                fontFamily = FontFamily.Monospace,
                            )
                            if (change.truncated) {
                                Spacer(Modifier.height(8.dp))
                                Text(
                                    "The change is long; the window shows its first part.",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/* --------------------------------- Tree -------------------------------- */

@Composable
private fun ForgeTreeView(
    repository: EntranceRepository,
    slug: String,
    sha: String,
    path: String,
    onDescend: (String) -> Unit,
    onFile: (String) -> Unit,
) {
    var attempt by remember(slug, sha, path) { mutableIntStateOf(0) }
    var reading by remember(slug, sha, path) { mutableStateOf<ForgeReading<ForgeTree>>(ForgeReading.OnTheRoad) }
    LaunchedEffect(slug, sha, path, attempt) {
        reading = ForgeReading.OnTheRoad
        reading = runCatching { repository.forgeTree(slug, sha, path) }.fold(
            onSuccess = { ForgeReading.InHand(it) },
            onFailure = { ForgeReading.Refused(it.message ?: "That file list could not be loaded. Check your connection and tap Try again.") },
        )
    }
    when (val state = reading) {
        ForgeReading.OnTheRoad ->
            Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        is ForgeReading.Refused -> ForgeDimNote(state.reason) { attempt++ }
        is ForgeReading.InHand -> {
            val tree = state.value
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                item {
                    Text(
                        if (tree.path.isEmpty()) shortSha(tree.sha) else tree.path,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(8.dp))
                }
                if (tree.entries.isEmpty()) {
                    item {
                        Text(
                            "Nothing stands here at that change.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                }
                items(tree.entries, key = { it.kind + ":" + it.name }) { entry ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable {
                                if (entry.kind == "tree") onDescend(entry.name) else onFile(entry.name)
                            }
                            .padding(vertical = 6.dp),
                    ) {
                        Text(
                            (if (entry.kind == "tree") "▸ " else "") + entry.name,
                            style = MaterialTheme.typography.titleSmall,
                            color = if (entry.kind == "tree") GoldBright else GoldPale,
                        )
                        if (entry.kind != "tree") {
                            entry.size?.let {
                                Text(
                                    "$it B",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        }
                    }
                }
            }
        }
    }
}

/* --------------------------------- File -------------------------------- */

@Composable
private fun ForgeFileView(
    repository: EntranceRepository,
    slug: String,
    sha: String,
    path: String,
) {
    var attempt by remember(slug, sha, path) { mutableIntStateOf(0) }
    var reading by remember(slug, sha, path) { mutableStateOf<ForgeReading<ForgeFile>>(ForgeReading.OnTheRoad) }
    LaunchedEffect(slug, sha, path, attempt) {
        reading = ForgeReading.OnTheRoad
        reading = runCatching { repository.forgeFile(slug, sha, path) }.fold(
            onSuccess = { ForgeReading.InHand(it) },
            onFailure = { ForgeReading.Refused(it.message ?: "That file could not be read.") },
        )
    }
    when (val state = reading) {
        ForgeReading.OnTheRoad ->
            Text("On the road…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        is ForgeReading.Refused -> ForgeDimNote(state.reason) { attempt++ }
        is ForgeReading.InHand -> {
            val file = state.value
            LazyColumn(modifier = Modifier.fillMaxSize()) {
                item {
                    Text(
                        file.path,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "${file.bytes} B · at ${shortSha(file.sha)}",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(12.dp))
                }
                if (file.binary) {
                    item {
                        Text(
                            "A binary file — named, never rendered.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                } else {
                    item {
                        Text(
                            file.text ?: "",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                            fontFamily = FontFamily.Monospace,
                        )
                        if (file.truncated) {
                            Spacer(Modifier.height(8.dp))
                            Text(
                                "The file is long; the window shows its first part.",
                                style = MaterialTheme.typography.bodySmall,
                                color = GoldBright,
                            )
                        }
                    }
                }
            }
        }
    }
}
