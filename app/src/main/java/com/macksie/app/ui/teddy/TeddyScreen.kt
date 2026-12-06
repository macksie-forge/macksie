package com.macksie.app.ui.teddy
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import com.macksie.app.library.LibraryRepository
import com.macksie.app.library.UploadAnswer
import com.macksie.app.teddy.KindNode
import com.macksie.app.teddy.KindPage
import com.macksie.app.teddy.NewKind
import com.macksie.app.teddy.Quest
import com.macksie.app.teddy.QuestsAnswer
import com.macksie.app.teddy.ShelfAnswer
import com.macksie.app.teddy.ShelvesAnswer
import com.macksie.app.teddy.Specimen
import com.macksie.app.teddy.TeddyRepository
import com.macksie.app.teddy.TeddyWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * TEDDY QUEST (TEDDY-QUEST.md §6 + §8, slice 1 "Scarlett's
 * shelf"): the field shelf inside KNOW (space 4).
 * Photograph a real thing, give it its name and its story,
 * and it stands on your shelf. The photograph rides the
 * Library's door — the Core strips its location marks
 * there, and the answer says so — and the landed path is
 * cataloged on the Teddy roads. My shelf is mine to edit;
 * the family shelf stands read-only beside it. A stopped
 * road shows the refusal whole, never a blank.
 */
@Composable
fun TeddyScreen(
    teddyRepository: TeddyRepository,
    libraryRepository: LibraryRepository,
    myName: String,
    onBack: () -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    var shelfAnswer by remember { mutableStateOf<ShelfAnswer?>(null) }
    var questsAnswer by remember { mutableStateOf<QuestsAnswer?>(null) }
    var shelvesAnswer by remember { mutableStateOf<ShelvesAnswer?>(null) }
    var offerText by remember { mutableStateOf("") }
    var offerFor by remember { mutableStateOf("") }
    var publicSpecimens by remember { mutableStateOf<List<Specimen>>(emptyList()) }
    var treeKinds by remember { mutableStateOf<List<KindNode>>(emptyList()) }
    var kindPage by remember { mutableStateOf<KindPage?>(null) }
    var proposals by remember { mutableStateOf<List<KindNode>>(emptyList()) }
    var keepers by remember { mutableStateOf<List<String>>(emptyList()) }
    var keeperMember by remember { mutableStateOf("") }
    var refusal by remember { mutableStateOf<String?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var loaded by remember { mutableStateOf(false) }

    // The photograph in flight: uploaded through the Library
    // door, waiting for its name and its story.
    var pending by remember { mutableStateOf<UploadAnswer?>(null) }
    var stripNote by remember { mutableStateOf<String?>(null) }
    var newName by remember { mutableStateOf("") }
    var newStory by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }

    // The in-place edit and the drop confirm, one at a time.
    var editingId by remember { mutableStateOf<String?>(null) }
    var editName by remember { mutableStateOf("") }
    var editStory by remember { mutableStateOf("") }
    var confirmDropId by remember { mutableStateOf<String?>(null) }

    // The catalog flow's shelf step: a standing shelf, no
    // shelf yet, or a new kind of thing proposed.
    var chosenKindId by remember { mutableStateOf<String?>(null) }
    var proposingKind by remember { mutableStateOf(false) }
    var newKindName by remember { mutableStateOf("") }
    var newKindParentId by remember { mutableStateOf<String?>(null) }
    var newKindLine by remember { mutableStateOf("") }

    // The specimen an added photograph belongs to.
    var addPhotoId by remember { mutableStateOf<String?>(null) }

    fun load() {
        scope.launch {
            runCatching { teddyRepository.shelf() }.fold(
                onSuccess = { answer ->
                    shelfAnswer = answer
                    runCatching { teddyRepository.tree() }
                        .onSuccess { treeKinds = it.kinds }
                    runCatching { teddyRepository.publicShelf() }
                        .onSuccess { publicSpecimens = it }
                    runCatching { teddyRepository.quests() }
                        .onSuccess { questsAnswer = it }
                    runCatching { teddyRepository.shelves() }
                        .onSuccess { shelvesAnswer = it }
                    if (answer.keeper) {
                        runCatching { teddyRepository.proposals() }
                            .onSuccess { proposals = it }
                    }
                },
                onFailure = {
                    if (shelfAnswer == null) {
                        refusal = it.message ?: "The road is closed just now."
                    } else {
                        note = it.message
                    }
                },
            )
            loaded = true
        }
    }
    LaunchedEffect(Unit) { load() }

    fun openKind(id: String) {
        scope.launch {
            runCatching { teddyRepository.kind(id) }.fold(
                onSuccess = { kindPage = it },
                onFailure = { note = it.message },
            )
        }
    }

    val picker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult
        busy = true
        scope.launch {
            val result = runCatching {
                val name = displayName(context, uri) ?: "phone-picture.jpg"
                val length = withContext(Dispatchers.IO) {
                    context.contentResolver.openAssetFileDescriptor(uri, "r")?.length ?: -1L
                }
                context.contentResolver.openInputStream(uri)?.use { stream ->
                    libraryRepository.upload("pictures", name, null, stream, length)
                } ?: throw IllegalStateException("That picture could not be read.")
            }
            busy = false
            result.fold(
                onSuccess = { answer ->
                    pending = answer
                    stripNote = TeddyWords.strippedWords(answer.stripped)
                    note = null
                },
                onFailure = { note = it.message },
            )
        }
    }

    // The added photograph: it rides the Library door first,
    // exactly like cataloging, then joins its specimen.
    val addPhotoPicker = rememberLauncherForActivityResult(
        ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        val target = addPhotoId
        addPhotoId = null
        if (uri == null || target == null) return@rememberLauncherForActivityResult
        busy = true
        scope.launch {
            val result = runCatching {
                val name = displayName(context, uri) ?: "phone-picture.jpg"
                val length = withContext(Dispatchers.IO) {
                    context.contentResolver.openAssetFileDescriptor(uri, "r")?.length ?: -1L
                }
                context.contentResolver.openInputStream(uri)?.use { stream ->
                    libraryRepository.upload("pictures", name, null, stream, length)
                } ?: throw IllegalStateException("That picture could not be read.")
            }
            result.fold(
                onSuccess = { answer ->
                    val verdict = TeddyWords.strippedWords(answer.stripped)
                    runCatching { teddyRepository.addPhoto(target, answer.path) }.fold(
                        onSuccess = {
                            note = "A new photo stands with it. $verdict"
                            load()
                        },
                        onFailure = { note = it.message },
                    )
                },
                onFailure = { note = it.message },
            )
            busy = false
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }

        val stopped = refusal
        if (stopped != null) {
            // A stopped road: the Core's sentence whole,
            // and no shelf invented under it.
            Text(stopped, style = MaterialTheme.typography.bodyLarge, color = GoldPale)
            return@Column
        }

        Text(
            "🐾 TEDDY QUEST",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            TeddyWords.HEAD_SENTENCE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        note?.let { spoken ->
            Spacer(Modifier.height(10.dp))
            Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        if (!loaded || shelfAnswer == null) {
            Text(
                "On the road…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            return@Column
        }
        val standing = shelfAnswer?.specimens.orEmpty()
        val mine = standing.filter { it.owner == myName }
        val family = standing.filter { it.owner != myName }

        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            item {
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "PHOTOGRAPH A THING",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Pick a photograph of a real thing from this phone. It comes home through the Photos door first.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(12.dp))
                    MacksieButton(
                        enabled = !busy,
                        onClick = { picker.launch("image/*") },
                    ) { Text(if (busy) "CARRYING…" else "PHOTOGRAPH A THING") }
                    val landed = pending
                    if (landed != null) {
                        stripNote?.let { verdict ->
                            Spacer(Modifier.height(10.dp))
                            Text(
                                verdict,
                                style = MaterialTheme.typography.bodyMedium,
                                color = GoldBright,
                            )
                        }
                        Spacer(Modifier.height(10.dp))
                        OutlinedTextField(
                            value = newName,
                            onValueChange = { newName = it.take(120) },
                            label = { Text("Its name") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(8.dp))
                        OutlinedTextField(
                            value = newStory,
                            onValueChange = { newStory = it.take(1000) },
                            label = { Text("Its story (it may be empty)") },
                            modifier = Modifier.fillMaxWidth(),
                        )
                        Spacer(Modifier.height(12.dp))
                        Text(
                            TeddyWords.SHELF_STEP_HEAD,
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(6.dp))
                        KindPicker(
                            kinds = treeKinds,
                            chosenId = if (proposingKind) null else chosenKindId,
                            onChoose = { chosenKindId = it; proposingKind = false },
                        )
                        if (!proposingKind && chosenKindId == null) {
                            Text(
                                TeddyWords.NO_SHELF_YET,
                                style = MaterialTheme.typography.bodySmall,
                                color = GoldBright,
                            )
                        }
                        Spacer(Modifier.height(6.dp))
                        MacksieSecondaryButton(
                            onClick = { proposingKind = !proposingKind },
                        ) { Text(TeddyWords.NEW_KIND_CHOICE) }
                        if (proposingKind) {
                            Spacer(Modifier.height(8.dp))
                            OutlinedTextField(
                                value = newKindName,
                                onValueChange = { newKindName = it.take(120) },
                                label = { Text(TeddyWords.NEW_KIND_NAME_LABEL) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(6.dp))
                            Text(
                                TeddyWords.NEW_KIND_PARENT_LABEL,
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            KindPicker(
                                kinds = treeKinds,
                                chosenId = newKindParentId,
                                onChoose = { newKindParentId = it },
                            )
                            Spacer(Modifier.height(6.dp))
                            OutlinedTextField(
                                value = newKindLine,
                                onValueChange = { newKindLine = it.take(300) },
                                label = { Text(TeddyWords.NEW_KIND_LINE_LABEL) },
                                singleLine = true,
                                modifier = Modifier.fillMaxWidth(),
                            )
                        }
                        Spacer(Modifier.height(10.dp))
                        MacksieButton(
                            enabled = !busy && newName.isNotBlank() &&
                                (!proposingKind || newKindName.isNotBlank()),
                            onClick = {
                                busy = true
                                scope.launch {
                                    runCatching {
                                        teddyRepository.catalog(
                                            landed.path,
                                            newName.trim(),
                                            newStory,
                                            kindId = if (proposingKind) null else chosenKindId,
                                            newKind = if (proposingKind) {
                                                NewKind(
                                                    name = newKindName.trim(),
                                                    parentId = newKindParentId,
                                                    line = newKindLine,
                                                )
                                            } else {
                                                null
                                            },
                                        )
                                    }.fold(
                                        onSuccess = { specimen ->
                                            note = "${specimen.name} stands on your shelf."
                                            pending = null
                                            stripNote = null
                                            newName = ""
                                            newStory = ""
                                            chosenKindId = null
                                            proposingKind = false
                                            newKindName = ""
                                            newKindParentId = null
                                            newKindLine = ""
                                            load()
                                        },
                                        onFailure = { note = it.message },
                                    )
                                    busy = false
                                }
                            },
                        ) { Text("PUT IT ON MY SHELF") }
                    }
                }
            }

            // ---- Quests (slice 4) ----
            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    TeddyWords.QUESTS_SECTION,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    TeddyWords.QUESTS_HEAD,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            val standingQuests = questsAnswer?.quests.orEmpty()
            if (standingQuests.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_QUESTS,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(standingQuests, key = { "quest-" + it.id }) { quest ->
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        quest.text,
                        style = MaterialTheme.typography.bodyLarge,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        TeddyWords.questSourceLine(quest, myName),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    quest.answered?.let { answer ->
                        Spacer(Modifier.height(2.dp))
                        Text(
                            TeddyWords.questAnsweredLine(answer),
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldBright,
                        )
                    }
                }
            }
            item {
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        TeddyWords.OFFER_QUEST,
                        style = MaterialTheme.typography.titleSmall,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(
                        value = offerText,
                        onValueChange = { offerText = it.take(300) },
                        label = { Text(TeddyWords.QUEST_TEXT_LABEL) },
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    OutlinedTextField(
                        value = offerFor,
                        onValueChange = { offerFor = it.take(120) },
                        label = { Text(TeddyWords.QUEST_FOR_LABEL) },
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(10.dp))
                    MacksieButton(
                        enabled = offerText.isNotBlank(),
                        onClick = {
                            scope.launch {
                                runCatching {
                                    teddyRepository.offerQuest(
                                        offerText.trim(),
                                        offerFor.trim().ifBlank { null },
                                    )
                                }.fold(
                                    onSuccess = { quest ->
                                        note = "Your quest stands: ${quest.text}"
                                        offerText = ""
                                        offerFor = ""
                                        load()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                    ) { Text(TeddyWords.OFFER_QUEST_BUTTON) }
                    val offered = questsAnswer?.offered.orEmpty()
                    if (offered.isNotEmpty()) {
                        Spacer(Modifier.height(12.dp))
                        Text(
                            TeddyWords.OFFERED_HEAD,
                            style = MaterialTheme.typography.titleSmall,
                            color = GoldBright,
                        )
                        offered.forEach { quest ->
                            Spacer(Modifier.height(6.dp))
                            Text(
                                quest.text,
                                style = MaterialTheme.typography.bodyMedium,
                                color = Starlight,
                            )
                            quest.offeredTo?.let { target ->
                                Text(
                                    TeddyWords.offeredForLine(target),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                            quest.answered?.let { answer ->
                                Text(
                                    TeddyWords.questAnsweredLine(answer),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                            }
                        }
                    }
                }
            }

            item {
                Text(
                    "MY SHELF",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
            }
            if (mine.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_MINE,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(mine, key = { it.id }) { specimen ->
                SpecimenCard(
                    specimen = specimen,
                    libraryRepository = libraryRepository,
                    mine = true,
                    editing = editingId == specimen.id,
                    editName = editName,
                    editStory = editStory,
                    onEditName = { editName = it },
                    onEditStory = { editStory = it },
                    onEdit = {
                        editingId = specimen.id
                        editName = specimen.name
                        editStory = specimen.story
                        confirmDropId = null
                    },
                    onSaveEdit = {
                        scope.launch {
                            runCatching {
                                teddyRepository.edit(specimen.id, editName.trim(), editStory)
                            }.fold(
                                onSuccess = { edited ->
                                    note = "${edited.name} stands as you told it."
                                    editingId = null
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    onCancelEdit = { editingId = null },
                    onMakeCard = {
                        scope.launch {
                            runCatching { teddyRepository.queuePortrait(specimen.id) }.fold(
                                onSuccess = {
                                    note = "${specimen.name}'s card is in line."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    confirmingDrop = confirmDropId == specimen.id,
                    onAskDrop = { confirmDropId = specimen.id; editingId = null },
                    onCancelDrop = { confirmDropId = null },
                    onDrop = {
                        scope.launch {
                            runCatching { teddyRepository.drop(specimen.id) }.fold(
                                onSuccess = {
                                    note = "${specimen.name} is taken down. Its photo stays in the Photos room."
                                    confirmDropId = null
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    kinds = treeKinds,
                    others = mine.filter { it.id != specimen.id },
                    onPlace = { kindId ->
                        scope.launch {
                            runCatching { teddyRepository.place(specimen.id, kindId) }.fold(
                                onSuccess = {
                                    note = "${specimen.name} stands on a new shelf."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    onAddPhoto = {
                        addPhotoId = specimen.id
                        addPhotoPicker.launch("image/*")
                    },
                    onMerge = { intoId ->
                        scope.launch {
                            runCatching { teddyRepository.merge(specimen.id, intoId) }.fold(
                                onSuccess = { survivor ->
                                    note = "${specimen.name} now stands with ${survivor.name}."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    answerableQuests = standingQuests.filter { !it.isAnswered },
                    onAnswerQuest = { quest ->
                        scope.launch {
                            runCatching { teddyRepository.answerQuest(quest.id, specimen.id) }.fold(
                                onSuccess = { outcome ->
                                    note = "${outcome.specimen.name} carries the quest's mark now."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    canGate = true,
                    onAsk = { photoPath ->
                        scope.launch {
                            runCatching { teddyRepository.ask(specimen.id, photoPath) }.fold(
                                onSuccess = {
                                    note = "The Table will look at ${specimen.name}'s photo."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    onNarrow = { photoPath ->
                        scope.launch {
                            runCatching { teddyRepository.narrow(specimen.id, photoPath) }.fold(
                                onSuccess = {
                                    note = "That photo is private again."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                )
            }

            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    "THE FAMILY SHELF",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
            }
            if (family.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_FAMILY,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(family, key = { it.id }) { specimen ->
                SpecimenCard(
                    specimen = specimen,
                    libraryRepository = libraryRepository,
                    mine = false,
                    editing = false,
                    editName = "",
                    editStory = "",
                    onEditName = {},
                    onEditStory = {},
                    onEdit = {},
                    onSaveEdit = {},
                    onCancelEdit = {},
                    onMakeCard = {},
                    confirmingDrop = false,
                    onAskDrop = {},
                    onCancelDrop = {},
                    onDrop = {},
                    kinds = emptyList(),
                    others = emptyList(),
                    onPlace = {},
                    onAddPhoto = {},
                    onMerge = {},
                    answerableQuests = emptyList(),
                    onAnswerQuest = {},
                    canGate = shelfAnswer?.canGate(specimen, myName) ?: false,
                    onAsk = { photoPath ->
                        scope.launch {
                            runCatching { teddyRepository.ask(specimen.id, photoPath) }.fold(
                                onSuccess = {
                                    note = "The Table will look at ${specimen.name}'s photo."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                    onNarrow = { photoPath ->
                        scope.launch {
                            runCatching { teddyRepository.narrow(specimen.id, photoPath) }.fold(
                                onSuccess = {
                                    note = "That photo is private again."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                )
            }

            // ---- The family shelves (slice 4) ----
            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    TeddyWords.SHELVES_SECTION,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    TeddyWords.SHELVES_HEAD,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            val myShelves = shelvesAnswer?.mine.orEmpty()
            val familyShelves = shelvesAnswer?.family.orEmpty()
            item {
                Text(
                    TeddyWords.MY_SHELVES,
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldBright,
                )
            }
            if (myShelves.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_SHELVES,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(myShelves, key = { "myshelf-" + it.kindId }) { shelf ->
                FamilyShelfPanel(shelf = shelf)
            }
            item {
                Spacer(Modifier.height(4.dp))
                Text(
                    TeddyWords.FAMILY_SHELVES,
                    style = MaterialTheme.typography.titleSmall,
                    color = GoldBright,
                )
            }
            if (familyShelves.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_SHELVES,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(familyShelves, key = { "famshelf-" + it.kindId }) { shelf ->
                FamilyShelfPanel(shelf = shelf)
            }

            // ---- The public shelf (slice 3) ----
            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    TeddyWords.PUBLIC_SHELF_SECTION,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    TeddyWords.PUBLIC_SHELF_HEAD,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            if (publicSpecimens.isEmpty()) {
                item {
                    Text(
                        TeddyWords.EMPTY_PUBLIC,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(publicSpecimens, key = { "public-" + it.id }) { specimen ->
                PublicSpecimenCard(
                    specimen = specimen,
                    libraryRepository = libraryRepository,
                    mine = specimen.owner == myName,
                    onFlag = { photoPath, childIdentifiable ->
                        scope.launch {
                            runCatching {
                                teddyRepository.flag(specimen.id, photoPath, childIdentifiable)
                            }.fold(
                                onSuccess = {
                                    note = "That photo is off the public shelf. The Table will look again."
                                    load()
                                },
                                onFailure = { note = it.message },
                            )
                        }
                    },
                )
            }

            // ---- The tree of things ----
            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    TeddyWords.TREE_SECTION,
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    TeddyWords.TREE_HEAD,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
            val page = kindPage
            if (page == null) {
                val limbs = treeKinds.filter { it.parentId == null }
                if (limbs.isEmpty()) {
                    item {
                        Text(
                            TeddyWords.EMPTY_TREE,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                }
                items(limbs, key = { "limb-" + it.id }) { kind ->
                    MacksieSecondaryButton(onClick = { openKind(kind.id) }) {
                        Text("${kind.name} — ${kind.specimenCount}")
                    }
                }
            } else {
                item {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        MacksieTextButton(onClick = { kindPage = null }) {
                            Text("‹ ${TeddyWords.TREE_SECTION}", color = VioletPale)
                        }
                        val kind = page.kind
                        if (kind != null) {
                            Text(
                                kind.name,
                                style = MaterialTheme.typography.titleMedium,
                                color = GoldBright,
                            )
                            if (kind.line.isNotBlank()) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    kind.line,
                                    style = MaterialTheme.typography.bodyMedium,
                                    color = Starlight,
                                )
                            }
                            kind.firstCataloger?.let { cataloger ->
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    TeddyWords.firstCatalogerLine(cataloger),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                            if (kind.isProposed) {
                                Spacer(Modifier.height(4.dp))
                                Text(
                                    TeddyWords.KIND_UNCONFIRMED,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                            }
                            // The pile (slice 4, §5): marks in
                            // clusters of five, only when the
                            // Core speaks a pile at all — a
                            // family account is told nothing,
                            // and nothing stands.
                            val pile = page.pile
                            if (pile != null && pile > 0) {
                                Spacer(Modifier.height(8.dp))
                                Text(
                                    TeddyWords.PILE_HEAD,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                                Text(
                                    TeddyWords.pileMarks(pile),
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = GoldBright,
                                )
                            }
                        }
                        if (page.children.isNotEmpty()) {
                            Spacer(Modifier.height(10.dp))
                            page.children.forEach { child ->
                                MacksieSecondaryButton(onClick = { openKind(child.id) }) {
                                    Text("${child.name} — ${child.specimenCount}")
                                }
                                Spacer(Modifier.height(6.dp))
                            }
                        }
                        Spacer(Modifier.height(8.dp))
                        if (page.specimens.isEmpty()) {
                            Text(
                                TeddyWords.EMPTY_KIND_PAGE,
                                style = MaterialTheme.typography.bodyMedium,
                                color = VioletPale,
                            )
                        } else {
                            page.specimens.forEach { standing ->
                                Text(
                                    standing.name,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = GoldBright,
                                )
                                Text(
                                    "Put here by ${standing.owner}",
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                                Spacer(Modifier.height(6.dp))
                            }
                        }
                    }
                }
            }

            // ---- The kind queue (keepers only) ----
            if (shelfAnswer?.keeper == true) {
                item {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        TeddyWords.KIND_QUEUE_SECTION,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        TeddyWords.QUEUE_HEAD,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
                if (proposals.isEmpty()) {
                    item {
                        Text(
                            TeddyWords.EMPTY_QUEUE,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                }
                items(proposals, key = { "proposal-" + it.id }) { proposal ->
                    ProposalCard(
                        proposal = proposal,
                        kinds = treeKinds,
                        onConfirm = { name, parentId ->
                            scope.launch {
                                runCatching {
                                    teddyRepository.confirmKind(proposal.id, name, parentId)
                                }.fold(
                                    onSuccess = {
                                        note = "${proposal.name} stands confirmed."
                                        load()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                        onMergeKinds = { intoId ->
                            scope.launch {
                                runCatching {
                                    teddyRepository.mergeKinds(proposal.id, intoId)
                                }.fold(
                                    onSuccess = {
                                        note = "${proposal.name} was merged into a standing shelf."
                                        load()
                                    },
                                    onFailure = { note = it.message },
                                )
                            }
                        },
                    )
                }
            }

            // ---- Kind keepers (founders only) ----
            if (shelfAnswer?.founder == true) {
                item {
                    TabletPanel(modifier = Modifier.fillMaxWidth()) {
                        Text(
                            TeddyWords.KIND_KEEPERS,
                            style = MaterialTheme.typography.titleMedium,
                            color = GoldBright,
                        )
                        Spacer(Modifier.height(8.dp))
                        OutlinedTextField(
                            value = keeperMember,
                            onValueChange = { keeperMember = it.take(120) },
                            label = { Text("A member's name") },
                            singleLine = true,
                            modifier = Modifier.fillMaxWidth(),
                        )
                        if (keepers.isNotEmpty()) {
                            Spacer(Modifier.height(6.dp))
                            Text(
                                "Keepers now: ${keepers.joinToString(", ")}",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                        }
                        Spacer(Modifier.height(10.dp))
                        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                            MacksieButton(
                                enabled = keeperMember.isNotBlank(),
                                onClick = {
                                    scope.launch {
                                        runCatching {
                                            teddyRepository.setKeeper(keeperMember.trim(), true)
                                        }.fold(
                                            onSuccess = { standing ->
                                                keepers = standing
                                                note = "${keeperMember.trim()} keeps the kinds now."
                                            },
                                            onFailure = { note = it.message },
                                        )
                                    }
                                },
                            ) { Text(TeddyWords.MAKE_KEEPER) }
                            MacksieSecondaryButton(
                                enabled = keeperMember.isNotBlank(),
                                onClick = {
                                    scope.launch {
                                        runCatching {
                                            teddyRepository.setKeeper(keeperMember.trim(), false)
                                        }.fold(
                                            onSuccess = { standing ->
                                                keepers = standing
                                                note = "${keeperMember.trim()} keeps the kinds no longer."
                                            },
                                            onFailure = { note = it.message },
                                        )
                                    }
                                },
                            ) { Text(TeddyWords.TAKE_KEEPING_BACK) }
                        }
                    }
                }
            }
        }
    }
}

/** A shelf picker: every kind in the tree, named with the
 *  shelf it hangs from. The chosen one stands filled. */
@Composable
private fun KindPicker(
    kinds: List<KindNode>,
    chosenId: String?,
    onChoose: (String?) -> Unit,
) {
    Column(verticalArrangement = Arrangement.spacedBy(6.dp)) {
        kinds.forEach { kind ->
            val parentName = kinds.firstOrNull { it.id == kind.parentId }?.name
            val label = if (parentName != null) {
                "${kind.name} — under $parentName"
            } else {
                kind.name
            }
            if (kind.id == chosenId) {
                MacksieButton(onClick = { onChoose(kind.id) }) { Text(label) }
            } else {
                MacksieSecondaryButton(onClick = { onChoose(kind.id) }) { Text(label) }
            }
        }
    }
}

/** One proposed kind in the keeper's queue: its name, the
 *  shelf it would hang from, who proposed it, its line, and
 *  how many specimens wait on it — with the keeper's acts. */
@Composable
private fun ProposalCard(
    proposal: KindNode,
    kinds: List<KindNode>,
    onConfirm: (String?, String?) -> Unit,
    onMergeKinds: (String) -> Unit,
) {
    var newName by remember(proposal.id) { mutableStateOf("") }
    var parentId by remember(proposal.id) { mutableStateOf(proposal.parentId) }
    var showParents by remember(proposal.id) { mutableStateOf(false) }
    var showMerge by remember(proposal.id) { mutableStateOf(false) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            proposal.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        val parentName = kinds.firstOrNull { it.id == proposal.parentId }?.name
        if (parentName != null) {
            Spacer(Modifier.height(2.dp))
            Text(
                "Under $parentName",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        proposal.proposedBy?.let { proposer ->
            Spacer(Modifier.height(2.dp))
            Text(
                "Proposed by $proposer.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (proposal.line.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                proposal.line,
                style = MaterialTheme.typography.bodyMedium,
                color = Starlight,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            "${proposal.specimenCount} things wait on this shelf.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(10.dp))
        OutlinedTextField(
            value = newName,
            onValueChange = { newName = it.take(120) },
            label = { Text("A new name for it (it may keep its name)") },
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = { showParents = !showParents }) {
            Text("THE SHELF IT HANGS FROM")
        }
        if (showParents) {
            Spacer(Modifier.height(6.dp))
            KindPicker(kinds = kinds, chosenId = parentId, onChoose = { parentId = it })
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(
                onClick = {
                    onConfirm(newName.trim().ifBlank { null }, parentId)
                },
            ) { Text(TeddyWords.CONFIRM_SHELF) }
            MacksieSecondaryButton(onClick = { showMerge = !showMerge }) {
                Text(TeddyWords.MERGE_KIND_INTO)
            }
        }
        if (showMerge) {
            Spacer(Modifier.height(8.dp))
            KindPicker(
                kinds = kinds.filter { it.isConfirmed && it.id != proposal.id },
                chosenId = null,
                onChoose = { chosen -> if (chosen != null) onMergeKinds(chosen) },
            )
        }
    }
}

/** One thing on a shelf: its photograph (sampled, like the
 *  Photos wall), its name, its story, and its portrait line.
 *  Mine carries its acts; the family's stands read-only. */
@Composable
private fun SpecimenCard(
    specimen: Specimen,
    libraryRepository: LibraryRepository,
    mine: Boolean,
    editing: Boolean,
    editName: String,
    editStory: String,
    onEditName: (String) -> Unit,
    onEditStory: (String) -> Unit,
    onEdit: () -> Unit,
    onSaveEdit: () -> Unit,
    onCancelEdit: () -> Unit,
    onMakeCard: () -> Unit,
    confirmingDrop: Boolean,
    onAskDrop: () -> Unit,
    onCancelDrop: () -> Unit,
    onDrop: () -> Unit,
    kinds: List<KindNode>,
    others: List<Specimen>,
    onPlace: (String) -> Unit,
    onAddPhoto: () -> Unit,
    onMerge: (String) -> Unit,
    answerableQuests: List<Quest> = emptyList(),
    onAnswerQuest: (Quest) -> Unit = {},
    canGate: Boolean = false,
    onAsk: (String) -> Unit = {},
    onNarrow: (String) -> Unit = {},
) {
    var showPlace by remember(specimen.id) { mutableStateOf(false) }
    var showMerge by remember(specimen.id) { mutableStateOf(false) }
    var showAnswer by remember(specimen.id) { mutableStateOf(false) }
    var mergeTarget by remember(specimen.id) { mutableStateOf<Specimen?>(null) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        val bitmap by rememberTeddyBitmap(libraryRepository, specimen.photoPath)
        val portraitBitmap by rememberTeddyBitmap(
            libraryRepository,
            specimen.portrait.path ?: "",
        )
        val shown = bitmap
        if (shown != null) {
            Image(
                bitmap = shown.asImageBitmap(),
                contentDescription = specimen.name,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(4f / 3f),
            )
            Spacer(Modifier.height(8.dp))
        }
        Text(
            specimen.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        if (!mine) {
            Spacer(Modifier.height(2.dp))
            Text(
                "Put here by ${specimen.owner}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (specimen.story.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                specimen.story,
                style = MaterialTheme.typography.bodyMedium,
                color = Starlight,
            )
        }
        Spacer(Modifier.height(6.dp))
        Text(
            TeddyWords.portraitLine(specimen.portrait),
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        // The made portrait (§2): it stands AFTER the original
        // photograph, never instead of it, under its label
        // words — the art is the art, and the photo above is
        // the truth of the thing.
        if (specimen.portrait.isReady) {
            val art = portraitBitmap
            if (art != null) {
                Spacer(Modifier.height(8.dp))
                Text(
                    TeddyWords.PORTRAIT_LABEL,
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                Spacer(Modifier.height(4.dp))
                Image(
                    bitmap = art.asImageBitmap(),
                    contentDescription = TeddyWords.PORTRAIT_LABEL,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(4f / 3f),
                )
                val maker = specimen.portrait.maker
                if (!maker.isNullOrBlank()) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        "${TeddyWords.PORTRAIT_MADE_BY} $maker",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
        }
        Spacer(Modifier.height(4.dp))
        Text(
            TeddyWords.kindLine(specimen),
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        if (specimen.kindStatus == "proposed") {
            Spacer(Modifier.height(2.dp))
            Text(
                TeddyWords.KIND_UNCONFIRMED,
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
        if (specimen.photos.isNotEmpty()) {
            Spacer(Modifier.height(2.dp))
            Text(
                TeddyWords.photosLine(specimen.photos),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        specimen.placement.forEach { move ->
            Spacer(Modifier.height(2.dp))
            Text(
                TeddyWords.placementLine(move),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        if (specimen.mergedNames.isNotEmpty()) {
            Spacer(Modifier.height(2.dp))
            Text(
                TeddyWords.mergedNamesLine(specimen.mergedNames),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        // The quest marks (slice 4): every quest this
        // thing answers, named on its card.
        specimen.quests.forEach { mark ->
            Spacer(Modifier.height(2.dp))
            Text(
                TeddyWords.questMarkLine(mark.text),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
        // Every photograph's gate standing (slice 3): read
        // by parent and child together, on mine and on the
        // family's cards alike. The gate buttons stand only
        // where the gate may be worked — my own things, and
        // a family child's when I am its linked parent; the
        // Core road is the real gate either way.
        val gatePhotos = specimen.photos.ifEmpty {
            if (specimen.photoPath.isNotBlank()) {
                listOf(com.macksie.app.teddy.SpecimenPhoto(specimen.photoPath, specimen.catalogedAt))
            } else {
                emptyList()
            }
        }
        gatePhotos.forEach { photo ->
            PhotoGateRow(
                specimen = specimen,
                photo = photo,
                libraryRepository = libraryRepository,
                showPhoto = photo.path != specimen.photoPath,
                canGate = canGate,
                onAsk = onAsk,
                onNarrow = onNarrow,
            )
        }
        if (!mine) return@TabletPanel
        if (editing) {
            Spacer(Modifier.height(10.dp))
            OutlinedTextField(
                value = editName,
                onValueChange = { onEditName(it.take(120)) },
                label = { Text("Its name") },
                singleLine = true,
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            OutlinedTextField(
                value = editStory,
                onValueChange = { onEditStory(it.take(1000)) },
                label = { Text("Its story (it may be empty)") },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(
                    enabled = editName.isNotBlank(),
                    onClick = onSaveEdit,
                ) { Text("SAVE") }
                MacksieSecondaryButton(onClick = onCancelEdit) { Text("KEEP IT AS IT WAS") }
            }
            return@TabletPanel
        }
        if (confirmingDrop) {
            Spacer(Modifier.height(10.dp))
            Text(
                TeddyWords.dropConfirmWords(specimen.name),
                style = MaterialTheme.typography.bodyMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(10.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = onDrop) { Text("TAKE IT DOWN") }
                MacksieSecondaryButton(onClick = onCancelDrop) { Text("KEEP IT") }
            }
            return@TabletPanel
        }
        Spacer(Modifier.height(10.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            if (!specimen.portrait.isQueued) {
                MacksieButton(onClick = onMakeCard) {
                    Text(
                        if (specimen.portrait.isReady || specimen.portrait.isHeld) {
                            TeddyWords.MAKE_CARD_AGAIN
                        } else {
                            "MAKE ITS CARD"
                        },
                    )
                }
            }
            MacksieSecondaryButton(onClick = onEdit) { Text("EDIT") }
            MacksieSecondaryButton(onClick = onAskDrop) { Text("TAKE IT DOWN") }
        }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = onAddPhoto) { Text(TeddyWords.ADD_PHOTO) }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = { showPlace = !showPlace; showMerge = false }) {
            Text(TeddyWords.PUT_ON_SHELF)
        }
        if (showPlace) {
            Spacer(Modifier.height(8.dp))
            KindPicker(
                kinds = kinds,
                chosenId = specimen.kindId,
                onChoose = { chosen ->
                    if (chosen != null) {
                        onPlace(chosen)
                        showPlace = false
                    }
                },
            )
        }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = { showMerge = !showMerge; showPlace = false }) {
            Text(TeddyWords.MERGE_INTO)
        }
        if (showMerge) {
            Spacer(Modifier.height(8.dp))
            val target = mergeTarget
            if (target == null) {
                if (others.isEmpty()) {
                    Text(
                        "You have no other thing to merge it into yet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    others.forEach { other ->
                        MacksieSecondaryButton(onClick = { mergeTarget = other }) {
                            Text(other.name)
                        }
                        Spacer(Modifier.height(6.dp))
                    }
                }
            } else {
                Text(
                    TeddyWords.mergeConfirmWords(specimen.name, target.name),
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
                Spacer(Modifier.height(8.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(
                        onClick = {
                            onMerge(target.id)
                            mergeTarget = null
                            showMerge = false
                        },
                    ) { Text("MERGE THEM") }
                    MacksieSecondaryButton(onClick = { mergeTarget = null }) { Text("KEEP THEM APART") }
                }
            }
        }
        Spacer(Modifier.height(8.dp))
        MacksieSecondaryButton(onClick = { showAnswer = !showAnswer }) {
            Text(TeddyWords.ANSWER_QUEST)
        }
        if (showAnswer) {
            Spacer(Modifier.height(8.dp))
            val unanswered = answerableQuests.filter { quest ->
                specimen.quests.none { it.id == quest.id }
            }
            if (unanswered.isEmpty()) {
                Text(
                    TeddyWords.NO_QUEST_TO_ANSWER,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                unanswered.forEach { quest ->
                    MacksieSecondaryButton(
                        onClick = {
                            onAnswerQuest(quest)
                            showAnswer = false
                        },
                    ) { Text(quest.text) }
                    Spacer(Modifier.height(6.dp))
                }
            }
        }
    }
}

/** One family shelf (slice 4): the kind-group's name, its
 *  holes as shaped marks with the kind names — lit ● when
 *  filled, hollow ○ when still out there — and the
 *  caption in words. Never a percentage, never a score. */
@Composable
private fun FamilyShelfPanel(shelf: com.macksie.app.teddy.TeddyShelf) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            shelf.name,
            style = MaterialTheme.typography.titleSmall,
            color = GoldBright,
        )
        Spacer(Modifier.height(6.dp))
        shelf.holes.forEach { hole ->
            Text(
                if (hole.lit) "● ${hole.name}" else "○ ${hole.name}",
                style = MaterialTheme.typography.bodyMedium,
                color = if (hole.lit) GoldBright else VioletPale,
            )
            Spacer(Modifier.height(2.dp))
        }
        Spacer(Modifier.height(4.dp))
        Text(
            TeddyWords.shelfCaption(shelf.litCount, shelf.holes.size),
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
    }
}

/** One photograph's standing at the public gate: its gate
 *  word in plain words, the house screen's sentences when
 *  they stand (the house's first look, not an accusation),
 *  the soft reason when the Table held it back, and the
 *  gate buttons where the gate may be worked. */
@Composable
private fun PhotoGateRow(
    specimen: Specimen,
    photo: com.macksie.app.teddy.SpecimenPhoto,
    libraryRepository: LibraryRepository,
    showPhoto: Boolean,
    canGate: Boolean,
    onAsk: (String) -> Unit,
    onNarrow: (String) -> Unit,
) {
    val publication = specimen.publicationFor(photo.path)
    val state = publication?.state ?: "private"
    Spacer(Modifier.height(8.dp))
    if (showPhoto) {
        val bitmap by rememberTeddyBitmap(libraryRepository, photo.path)
        val shown = bitmap
        if (shown != null) {
            Image(
                bitmap = shown.asImageBitmap(),
                contentDescription = specimen.name,
                contentScale = ContentScale.Crop,
                modifier = Modifier
                    .fillMaxWidth()
                    .aspectRatio(4f / 3f),
            )
            Spacer(Modifier.height(6.dp))
        }
    }
    Text(
        TeddyWords.gateLine(publication),
        style = MaterialTheme.typography.bodyMedium,
        color = if (state == "public") GoldBright else VioletPale,
    )
    if (publication != null && publication.flags.isNotEmpty() && state != "public") {
        Spacer(Modifier.height(2.dp))
        Text(
            TeddyWords.flagsLine(publication.flags),
            style = MaterialTheme.typography.bodySmall,
            color = GoldBright,
        )
    }
    if (!canGate) return
    Spacer(Modifier.height(6.dp))
    when (state) {
        "private", "held" -> MacksieButton(onClick = { onAsk(photo.path) }) {
            Text(TeddyWords.ASK_PUBLIC)
        }
        "waiting", "public" -> MacksieSecondaryButton(onClick = { onNarrow(photo.path) }) {
            Text(TeddyWords.NARROW_PRIVATE)
        }
    }
}

/** One specimen on the public shelf: its name, its story,
 *  its kind, and only its cleared photos — each with the
 *  flag, on someone else's photo, in its two plain choices. */
@Composable
private fun PublicSpecimenCard(
    specimen: Specimen,
    libraryRepository: LibraryRepository,
    mine: Boolean,
    onFlag: (String, Boolean) -> Unit,
) {
    var flaggingPath by remember(specimen.id) { mutableStateOf<String?>(null) }
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Text(
            specimen.name,
            style = MaterialTheme.typography.titleMedium,
            color = GoldBright,
        )
        Spacer(Modifier.height(2.dp))
        Text(
            "Put here by ${specimen.owner}",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        if (specimen.story.isNotBlank()) {
            Spacer(Modifier.height(4.dp))
            Text(
                specimen.story,
                style = MaterialTheme.typography.bodyMedium,
                color = Starlight,
            )
        }
        Spacer(Modifier.height(4.dp))
        Text(
            TeddyWords.kindLine(specimen),
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        specimen.clearedPhotos().forEach { photo ->
            Spacer(Modifier.height(8.dp))
            val bitmap by rememberTeddyBitmap(libraryRepository, photo.path)
            val shown = bitmap
            if (shown != null) {
                Image(
                    bitmap = shown.asImageBitmap(),
                    contentDescription = specimen.name,
                    contentScale = ContentScale.Crop,
                    modifier = Modifier
                        .fillMaxWidth()
                        .aspectRatio(4f / 3f),
                )
                Spacer(Modifier.height(6.dp))
            }
            Text(
                TeddyWords.gateLine(specimen.publicationFor(photo.path)),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            if (mine) return@forEach
            Spacer(Modifier.height(6.dp))
            if (flaggingPath != photo.path) {
                MacksieSecondaryButton(onClick = { flaggingPath = photo.path }) {
                    Text(TeddyWords.FLAG_PHOTO)
                }
            } else {
                Text(
                    TeddyWords.FLAG_WORDS,
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Spacer(Modifier.height(6.dp))
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { onFlag(photo.path, false); flaggingPath = null }) {
                        Text(TeddyWords.FLAG_PERSON)
                    }
                    MacksieButton(onClick = { onFlag(photo.path, true); flaggingPath = null }) {
                        Text(TeddyWords.FLAG_CHILD)
                    }
                }
                Spacer(Modifier.height(6.dp))
                MacksieSecondaryButton(onClick = { flaggingPath = null }) { Text("KEEP IT") }
            }
        }
    }
}

/** A specimen's photograph, fetched through the Library and
 *  decoded sampled, the way the Photos wall samples its own. */
@Composable
private fun rememberTeddyBitmap(
    repository: LibraryRepository,
    photoPath: String,
): androidx.compose.runtime.State<Bitmap?> =
    produceState<Bitmap?>(initialValue = null, photoPath) {
        if (photoPath.isBlank()) return@produceState
        value = runCatching {
            val bytes = repository.bytes("pictures", photoPath)
            withContext(Dispatchers.Default) {
                val options = BitmapFactory.Options().apply { inSampleSize = 4 }
                BitmapFactory.decodeByteArray(bytes, 0, bytes.size, options)
            }
        }.getOrNull()
    }

/** The picked picture's own name, from the phone's books. */
private fun displayName(context: android.content.Context, uri: Uri): String? {
    return runCatching {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val index = cursor.getColumnIndex(android.provider.OpenableColumns.DISPLAY_NAME)
            if (index >= 0 && cursor.moveToFirst()) cursor.getString(index) else null
        }
    }.getOrNull()
}
