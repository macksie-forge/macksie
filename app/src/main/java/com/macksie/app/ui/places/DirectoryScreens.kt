package com.macksie.app.ui.places
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.Checkbox
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.directory.BusinessList
import com.macksie.app.directory.BusinessPage
import com.macksie.app.directory.BusinessSummary
import com.macksie.app.directory.DirectoryCoverage
import com.macksie.app.directory.DirectoryRepository
import com.macksie.app.directory.DirectoryThread
import com.macksie.app.directory.DirectoryWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch
import java.text.SimpleDateFormat
import java.util.Date
import java.util.Locale

private fun commentTime(unix: Long): String =
    SimpleDateFormat("MMM d, yyyy, h:mm a", Locale.US).format(Date(unix * 1000))

/**
 * THE BUSINESSES OF A PLACE (BUSINESS-DIRECTORY.md §6, the
 * app face): the list behind the Commons room's Businesses
 * door. It opens with the directory's own sentence — the
 * coverage road's words — then the place's businesses in
 * name order, or newest discussion first when that toggle
 * stands, paged on the road's limit/before idiom, with a
 * name search scoped to the place. Every control is
 * labelled in words.
 */
@Composable
fun DirectoryListScreen(
    directoryRepository: DirectoryRepository,
    placeId: String,
    placeName: String,
    onOpenBusiness: (String) -> Unit,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var coverage by remember { mutableStateOf<DirectoryCoverage?>(null) }
    var list by remember { mutableStateOf<BusinessList?>(null) }
    var businesses by remember { mutableStateOf<List<BusinessSummary>>(emptyList()) }
    var discussed by remember { mutableStateOf(false) }
    var searchDraft by remember { mutableStateOf("") }
    var searching by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var closed by remember { mutableStateOf<String?>(null) }
    var busy by remember { mutableStateOf(false) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == DirectoryWords.NOT_SHELVED_SENTENCE || message == DirectoryWords.FAMILY_SENTENCE) {
            closed = message
        } else {
            note = message
        }
    }

    fun loadFirst() {
        scope.launch {
            val query = searching
            runCatching {
                if (query != null) {
                    directoryRepository.search(query, placeId)
                } else {
                    directoryRepository.businessesInPlace(placeId, discussed)
                }
            }
                .onSuccess {
                    list = it
                    businesses = it.businesses
                }
                .onFailure { spokenFailure(it) }
        }
    }

    fun loadMore() {
        val last = businesses.lastOrNull() ?: return
        if (busy) return
        busy = true
        scope.launch {
            val query = searching
            runCatching {
                if (query != null) {
                    directoryRepository.search(query, placeId, before = last.id)
                } else {
                    directoryRepository.businessesInPlace(placeId, discussed, before = last.id)
                }
            }
                .onSuccess {
                    list = it
                    businesses = businesses + it.businesses
                }
                .onFailure { spokenFailure(it) }
            busy = false
        }
    }

    LaunchedEffect(placeId) {
        runCatching { directoryRepository.coverage() }
            .onSuccess { coverage = it }
            .onFailure { spokenFailure(it) }
        loadFirst()
    }

    if (closed != null) {
        Column(Modifier.fillMaxSize().padding(24.dp)) {
            Text(DirectoryWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(12.dp))
            Text(closed!!, style = MaterialTheme.typography.bodyLarge, color = VioletPale)
            Spacer(Modifier.height(16.dp))
            MacksieButton(onClick = onBack) { Text("BACK TO THE PLACE") }
        }
        return
    }

    Column(Modifier.fillMaxSize().padding(24.dp)) {
        Text(DirectoryWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            coverage?.about?.ifBlank { null } ?: DirectoryWords.ABOUT,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            "Businesses in $placeName.",
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        coverage?.let { held ->
            Spacer(Modifier.height(2.dp))
            Text(
                "${DirectoryWords.grouped(held.totalBusinesses)} businesses are listed in the directory, in ${held.regions.size} region${if (held.regions.size == 1) "" else "s"}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(singleLine = false,
            value = searchDraft,
            onValueChange = { searchDraft = it },
            label = DirectoryWords.SEARCH_HINT,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(
                onClick = {
                    searching = searchDraft.trim().ifBlank { null }
                    loadFirst()
                },
            ) { Text("SEARCH") }
            if (searching != null) {
                Spacer(Modifier.padding(4.dp))
                MacksieSecondaryButton(
                    onClick = {
                        searching = null
                        searchDraft = ""
                        loadFirst()
                    },
                ) { Text("SHOW ALL") }
            }
        }
        Spacer(Modifier.height(8.dp))
        Row {
            if (discussed) {
                MacksieSecondaryButton(
                    onClick = {
                        discussed = false
                        loadFirst()
                    },
                ) { Text("NAME ORDER") }
                Spacer(Modifier.padding(4.dp))
                MacksieButton(onClick = {}) { Text("NEWEST DISCUSSION") }
            } else {
                MacksieButton(onClick = {}) { Text("NAME ORDER") }
                Spacer(Modifier.padding(4.dp))
                MacksieSecondaryButton(
                    onClick = {
                        discussed = true
                        loadFirst()
                    },
                ) { Text("NEWEST DISCUSSION") }
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            DirectoryWords.LIST_INTRO,
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        val standing = list
        if (standing != null && businesses.isEmpty()) {
            Text(
                if (searching != null) "No business here is listed under that name."
                else "No businesses are listed here yet.",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else {
            LazyColumn(Modifier.weight(1f)) {
                items(businesses) { business ->
                    TabletPanel(
                        modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)
                            .clickable { onOpenBusiness(business.id) },
                    ) {
                        Text(
                            business.name,
                            style = MaterialTheme.typography.bodyLarge,
                            color = GoldPale,
                        )
                        val category = DirectoryWords.categoryWords(business.basicCategory)
                        if (category.isNotEmpty()) {
                            Spacer(Modifier.height(2.dp))
                            Text(
                                category,
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                        Spacer(Modifier.height(2.dp))
                        Text(
                            DirectoryWords.anchorLine(business.anchor),
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(2.dp))
                        Text(
                            if (business.thread.materialized) {
                                when (business.thread.commentCount) {
                                    1 -> "1 comment in its thread."
                                    else -> "${business.thread.commentCount} comments in its thread."
                                }
                            } else {
                                DirectoryWords.THREAD_EMPTY
                            },
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                    }
                }
            }
            if (standing != null && businesses.size < standing.count) {
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { loadMore() }) {
                    Text("SHOW MORE BUSINESSES")
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onBack) { Text("BACK TO THE PLACE") }
    }
}

/**
 * ONE BUSINESS'S PAGE: its dataset facts in plain words —
 * name, category, address, phone and website where the
 * record carries them — the anchor's honest words, its
 * sources with their licences in small print, the
 * corrections note, and its thread. Speaking stands at the
 * thread's foot: a comment box, a "This is a correction"
 * toggle, and a Flag act on each comment.
 */
@Composable
fun BusinessScreen(
    directoryRepository: DirectoryRepository,
    bizId: String,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var page by remember { mutableStateOf<BusinessPage?>(null) }
    var thread by remember { mutableStateOf<DirectoryThread?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var closed by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }
    var correction by remember { mutableStateOf(false) }
    var expanded by remember { mutableStateOf<Set<String>>(emptySet()) }
    var busy by remember { mutableStateOf(false) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == DirectoryWords.NOT_SHELVED_SENTENCE || message == DirectoryWords.FAMILY_SENTENCE) {
            closed = message
        } else {
            note = message
        }
    }

    fun loadThread() {
        scope.launch {
            runCatching { directoryRepository.comments(bizId) }
                .onSuccess { thread = it }
                .onFailure { spokenFailure(it) }
        }
    }

    fun loadMoreThread() {
        val last = thread?.comments?.lastOrNull() ?: return
        if (busy) return
        busy = true
        scope.launch {
            runCatching { directoryRepository.comments(bizId, before = last.postId) }
                .onSuccess { more ->
                    val standing = thread
                    if (standing != null) {
                        thread = standing.copy(
                            comments = standing.comments + more.comments,
                        )
                    }
                }
                .onFailure { spokenFailure(it) }
            busy = false
        }
    }

    LaunchedEffect(bizId) {
        runCatching { directoryRepository.business(bizId) }
            .onSuccess { page = it }
            .onFailure { spokenFailure(it) }
        loadThread()
    }

    if (closed != null) {
        Column(Modifier.fillMaxSize().padding(24.dp)) {
            Text(DirectoryWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(12.dp))
            Text(closed!!, style = MaterialTheme.typography.bodyLarge, color = VioletPale)
            Spacer(Modifier.height(16.dp))
            MacksieButton(onClick = onBack) { Text("BACK TO THE BUSINESSES") }
        }
        return
    }

    Column(Modifier.fillMaxSize().padding(24.dp)) {
        val standing = page
        if (standing == null) {
            Text(
                "Opening the page…",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else if (standing.retired) {
            Text(
                standing.words ?: DirectoryWords.RETIRED_WORDS,
                style = MaterialTheme.typography.bodyLarge,
                color = GoldPale,
            )
        } else {
            val facts = standing.facts!!
            Text(facts.name, style = MaterialTheme.typography.titleLarge, color = GoldPale)
            val category = DirectoryWords.categoryWords(facts.basicCategory)
            if (category.isNotEmpty()) {
                Spacer(Modifier.height(2.dp))
                Text(category, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            facts.brand?.let { brand ->
                Spacer(Modifier.height(2.dp))
                Text("Brand: $brand.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            Spacer(Modifier.height(4.dp))
            Text(
                DirectoryWords.anchorLine(facts.anchor),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            facts.address.freeform?.let { address ->
                Spacer(Modifier.height(4.dp))
                Text(address, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
            }
            facts.phones.forEach { phone ->
                Spacer(Modifier.height(2.dp))
                Text("Phone: $phone", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            facts.websites.forEach { website ->
                Spacer(Modifier.height(2.dp))
                Text("Website: $website", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
            if (facts.sources.isNotEmpty()) {
                Spacer(Modifier.height(8.dp))
                facts.sources.forEach { source ->
                    Text(
                        "From ${source.dataset}. Available under ${source.license}.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
            Spacer(Modifier.height(2.dp))
            Text(
                "Listed from the Overture Maps ${facts.refresh.overtureRelease} release, taken in ${facts.refresh.ingestedAt}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            standing.correctionsNote?.let { words ->
                Spacer(Modifier.height(8.dp))
                Text(words, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            if (standing.thread.correctionCount > 0) {
                Spacer(Modifier.height(2.dp))
                Text(
                    when (standing.thread.correctionCount) {
                        1 -> "1 proposed correction stands in the thread."
                        else -> "${standing.thread.correctionCount} proposed corrections stand in the thread."
                    },
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
            }
        }
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))
        Text("THE THREAD", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        val standingThread = thread
        if (standingThread != null && (!standingThread.materialized || standingThread.comments.isEmpty())) {
            Text(
                DirectoryWords.THREAD_EMPTY,
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else if (standingThread != null) {
            LazyColumn(Modifier.weight(1f)) {
                items(standingThread.comments) { comment ->
                    TabletPanel(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                        val stateWords = DirectoryWords.stateLine(comment)
                        val showBody = comment.body != null &&
                            (!comment.collapsed || comment.postId in expanded)
                        if (showBody) {
                            Text(
                                comment.body ?: "",
                                style = MaterialTheme.typography.bodyLarge,
                                color = GoldPale,
                            )
                        }
                        if (stateWords.isNotEmpty()) {
                            if (showBody || comment.body != null) Spacer(Modifier.height(2.dp))
                            Text(
                                stateWords,
                                style = MaterialTheme.typography.bodyMedium,
                                color = GoldBright,
                            )
                        }
                        if (comment.collapsed && comment.body != null && comment.postId !in expanded) {
                            Spacer(Modifier.height(4.dp))
                            MacksieTextButton(onClick = { expanded = expanded + comment.postId }) {
                                Text("READ THE WORDS")
                            }
                        }
                        Spacer(Modifier.height(2.dp))
                        Text(
                            "${comment.author} · ${commentTime(comment.createdAtUnix)}",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                        comment.correctionLabel?.let { label ->
                            Spacer(Modifier.height(2.dp))
                            Text(
                                label,
                                style = MaterialTheme.typography.bodySmall,
                                color = GoldBright,
                            )
                        }
                        val marks = DirectoryWords.marksLine(comment.marks)
                        if (marks.isNotEmpty()) {
                            Spacer(Modifier.height(2.dp))
                            Text(
                                marks,
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                        if (comment.state != "removed" && comment.state != "quarantined") {
                            Spacer(Modifier.height(4.dp))
                            MacksieTextButton(
                                onClick = {
                                    if (busy) return@MacksieTextButton
                                    busy = true
                                    scope.launch {
                                        runCatching {
                                            directoryRepository.mark(bizId, comment.postId, "flag")
                                        }
                                            .onSuccess {
                                                note = "Flagged. The Table will look at these words."
                                                loadThread()
                                            }
                                            .onFailure { spokenFailure(it) }
                                        busy = false
                                    }
                                },
                            ) { Text("FLAG") }
                        }
                    }
                }
            }
            if (standingThread.comments.size < standingThread.count) {
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = { loadMoreThread() }) {
                    Text("SHOW MORE COMMENTS")
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(singleLine = false,
            value = draft,
            onValueChange = { draft = it },
            label = DirectoryWords.COMMENT_HINT,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(4.dp))
        Row {
            Checkbox(
                checked = correction,
                onCheckedChange = { correction = it },
            )
            Text(
                "This is a correction",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
                modifier = Modifier.padding(top = 12.dp),
            )
        }
        Spacer(Modifier.height(8.dp))
        MacksieButton(
            onClick = {
                val text = draft.trim()
                if (text.isEmpty() || busy) return@MacksieButton
                busy = true
                scope.launch {
                    runCatching { directoryRepository.postComment(bizId, text, correction) }
                        .onSuccess {
                            draft = ""
                            correction = false
                            note = null
                            runCatching { directoryRepository.business(bizId) }
                                .onSuccess { page = it }
                                .onFailure { spokenFailure(it) }
                            loadThread()
                        }
                        .onFailure { spokenFailure(it) }
                    busy = false
                }
            },
        ) { Text("POST") }
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onBack) { Text("BACK TO THE BUSINESSES") }
    }
}
