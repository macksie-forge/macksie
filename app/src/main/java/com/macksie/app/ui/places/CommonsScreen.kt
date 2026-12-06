package com.macksie.app.ui.places
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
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
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp
import com.macksie.app.directory.DirectoryRepository
import com.macksie.app.directory.DirectoryWords
import com.macksie.app.places.MyPlaces
import com.macksie.app.places.Petition
import com.macksie.app.places.PlaceBoard
import com.macksie.app.places.PlaceRoom
import com.macksie.app.places.PlaceTree
import com.macksie.app.places.PlacesRepository
import com.macksie.app.places.PlacesWords
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

private enum class CommonsFace { WALK, BOARD, MINE, PETITIONS, BUSINESSES, BUSINESS }

/**
 * THE COMMONS (a door on the Plaza panel, space 14, beside
 * the Work Board door): the place browser. It opens at my
 * home place, or at Earth when I have declared none. Walk
 * down by tapping a child; walk up by tapping a stone on
 * the path at the top. A dark place reads "No one yet." —
 * it is not locked and it is not greyed; any member may
 * walk through it and read its board.
 *
 * The room shows the place's light in plain words and its
 * members as a number. No names stand on the people shelf
 * in this slice: the Core lists no one, and this face
 * invents no roster. A town-or-city-level place that is
 * not yet my home offers MAKE THIS MY HOME (home only —
 * roots and road are left for a later face). Where the
 * room's benevolence field names a place, its door opens
 * the Hearthstone board face. Where the room's furniture
 * carries the directory's count, a Businesses door stands
 * beside it with the true count in plain words, opening the
 * place's business list and, from there, each business's
 * page and thread.
 *
 * Family accounts never see this door: the Plaza is an
 * absent space in family mode, so the panel that carries
 * the door never stands there. The Core's family sentence
 * at declare is the backstop and is shown whole.
 */
@Composable
fun CommonsScreen(
    placesRepository: PlacesRepository,
    directoryRepository: DirectoryRepository,
    myName: String,
    onOpenHearthstone: () -> Unit,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var face by remember { mutableStateOf(CommonsFace.WALK) }
    var mine by remember { mutableStateOf<MyPlaces?>(null) }
    var tree by remember { mutableStateOf<PlaceTree?>(null) }
    var room by remember { mutableStateOf<PlaceRoom?>(null) }
    var board by remember { mutableStateOf<PlaceBoard?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var closed by remember { mutableStateOf<String?>(null) }
    var draft by remember { mutableStateOf("") }
    var busy by remember { mutableStateOf(false) }
    var petitions by remember { mutableStateOf<List<Petition>>(emptyList()) }
    var petitionName by remember { mutableStateOf("") }
    var decisionWords by remember { mutableStateOf<Map<Long, String>>(emptyMap()) }
    var welcomeDraft by remember { mutableStateOf("") }
    var dutyName by remember { mutableStateOf("") }
    var directoryBiz by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == PlacesWords.NOT_SHELVED_SENTENCE) {
            closed = message
        } else {
            note = message
        }
    }

    fun standAt(placeId: String) {
        scope.launch {
            runCatching { placesRepository.tree(placeId) }
                .onSuccess { tree = it }
                .onFailure { spokenFailure(it) }
            runCatching { placesRepository.room(placeId) }
                .onSuccess { room = it }
                .onFailure { spokenFailure(it) }
        }
    }

    fun loadPetitions() {
        scope.launch {
            runCatching { placesRepository.petitions() }
                .onSuccess { petitions = it }
                .onFailure { spokenFailure(it) }
        }
    }

    fun loadBoard(placeId: String) {
        scope.launch {
            runCatching { placesRepository.board(placeId) }
                .onSuccess { board = it }
                .onFailure { spokenFailure(it) }
        }
    }

    LaunchedEffect(Unit) {
        val mineNow = runCatching { placesRepository.mine() }
            .onSuccess { mine = it }
            .onFailure { spokenFailure(it) }
            .getOrNull()
        standAt(PlacesWords.startPlace(mineNow))
    }

    if (closed != null) {
        Column(
            Modifier.fillMaxSize().padding(24.dp),
        ) {
            Text(PlacesWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
            Spacer(Modifier.height(12.dp))
            Text(closed!!, style = MaterialTheme.typography.bodyLarge, color = VioletPale)
            Spacer(Modifier.height(16.dp))
            MacksieButton(onClick = onBack) { Text("BACK") }
        }
        return
    }

    when (face) {
        CommonsFace.BOARD -> {
            val standing = room
            Column(Modifier.fillMaxSize().padding(24.dp)) {
                Text(
                    "THE BOARD",
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    PlacesWords.BOARD_INTRO,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                if (standing != null) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        standing.place.name,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldBright,
                    )
                }
                note?.let {
                    Spacer(Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                Spacer(Modifier.height(12.dp))
                val posts = board?.posts.orEmpty()
                if (board != null && posts.isEmpty()) {
                    Text(
                        PlacesWords.BOARD_EMPTY,
                        style = MaterialTheme.typography.bodyLarge,
                        color = VioletPale,
                    )
                } else {
                    LazyColumn(Modifier.weight(1f)) {
                        items(posts) { post ->
                            TabletPanel(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                                Text(
                                    post.body,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = GoldPale,
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    post.author,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                                val boardChapter = standing?.chapter
                                if (boardChapter != null && post.postId in boardChapter.pins) {
                                    Spacer(Modifier.height(2.dp))
                                    Text(
                                        "Pinned by the steward.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = GoldBright,
                                    )
                                }
                                if (boardChapter?.you?.stewardship == true && standing != null) {
                                    Spacer(Modifier.height(4.dp))
                                    val pinnedNow = post.postId in boardChapter.pins
                                    MacksieTextButton(
                                        onClick = {
                                            if (busy) return@MacksieTextButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.pinPost(
                                                        standing.place.id,
                                                        post.postId,
                                                        !pinnedNow,
                                                    )
                                                }
                                                    .onSuccess {
                                                        note = null
                                                        standAt(standing.place.id)
                                                    }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text(if (pinnedNow) "UNPIN" else "PIN") }
                                }
                            }
                        }
                    }
                }
                if (standing != null) {
                    Spacer(Modifier.height(12.dp))
                    MacksieTextField(singleLine = false,
                        value = draft,
                        onValueChange = { draft = it },
                        label = "Say something here",
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = {
                            val text = draft.trim()
                            if (text.isEmpty() || busy) return@MacksieButton
                            busy = true
                            scope.launch {
                                runCatching { placesRepository.postToBoard(standing.place.id, text) }
                                    .onSuccess {
                                        draft = ""
                                        note = null
                                        loadBoard(standing.place.id)
                                    }
                                    .onFailure { spokenFailure(it) }
                                busy = false
                            }
                        },
                    ) { Text("POST") }
                }
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { face = CommonsFace.WALK; note = null }) { Text("BACK TO THE PLACE") }
            }
            return
        }

        CommonsFace.BUSINESSES -> {
            val standing = room
            if (standing == null) {
                Column(Modifier.fillMaxSize().padding(24.dp)) {
                    Text(
                        "Walking…",
                        style = MaterialTheme.typography.bodyLarge,
                        color = VioletPale,
                    )
                }
            } else {
                DirectoryListScreen(
                    directoryRepository = directoryRepository,
                    placeId = standing.place.id,
                    placeName = standing.place.name,
                    onOpenBusiness = { bizId ->
                        directoryBiz = bizId
                        face = CommonsFace.BUSINESS
                    },
                    onBack = { face = CommonsFace.WALK; note = null },
                )
            }
            return
        }

        CommonsFace.BUSINESS -> {
            val bizId = directoryBiz
            if (bizId == null) {
                Column(Modifier.fillMaxSize().padding(24.dp)) {
                    Text(
                        "Walking…",
                        style = MaterialTheme.typography.bodyLarge,
                        color = VioletPale,
                    )
                }
            } else {
                BusinessScreen(
                    directoryRepository = directoryRepository,
                    bizId = bizId,
                    onBack = { face = CommonsFace.BUSINESSES; note = null },
                )
            }
            return
        }

        CommonsFace.PETITIONS -> {
            val standing = room
            Column(Modifier.fillMaxSize().padding(24.dp)) {
                Text(
                    PlacesWords.PETITIONS_TITLE,
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    PlacesWords.PETITIONS_INTRO,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                note?.let {
                    Spacer(Modifier.height(8.dp))
                    Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                if (standing != null) {
                    Spacer(Modifier.height(12.dp))
                    Text(
                        "Ask for a new place under ${standing.place.name}.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(singleLine = false,
                        value = petitionName,
                        onValueChange = { petitionName = it },
                        label = "The name of the missing place",
                        modifier = Modifier.fillMaxWidth(),
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = {
                            val name = petitionName.trim()
                            if (busy) return@MacksieButton
                            busy = true
                            scope.launch {
                                runCatching { placesRepository.propose(name, standing.place.id) }
                                    .onSuccess {
                                        petitionName = ""
                                        note = null
                                        loadPetitions()
                                    }
                                    .onFailure { spokenFailure(it) }
                                busy = false
                            }
                        },
                    ) { Text(PlacesWords.PETITION_ASK) }
                }
                Spacer(Modifier.height(12.dp))
                LazyColumn(Modifier.weight(1f)) {
                    items(petitions) { petition ->
                        TabletPanel(modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)) {
                            Text(
                                petition.name,
                                style = MaterialTheme.typography.bodyLarge,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                "under ${petition.parentName}",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                if (petition.mine) {
                                    "${PlacesWords.PETITION_MINE} Asked by ${petition.by}."
                                } else {
                                    "Asked by ${petition.by}."
                                },
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                PlacesWords.petitionStateLine(petition),
                                style = MaterialTheme.typography.bodyMedium,
                                color = GoldBright,
                            )
                            if (petition.decidable) {
                                Spacer(Modifier.height(8.dp))
                                MacksieTextField(singleLine = false,
                                    value = decisionWords[petition.id] ?: "",
                                    onValueChange = { value ->
                                        decisionWords = decisionWords + (petition.id to value)
                                    },
                                    label = "The Table's words",
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                Spacer(Modifier.height(8.dp))
                                Row {
                                    MacksieButton(
                                        onClick = {
                                            if (busy) return@MacksieButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.decide(
                                                        petition.id,
                                                        true,
                                                        decisionWords[petition.id] ?: "",
                                                    )
                                                }
                                                    .onSuccess {
                                                        note = null
                                                        loadPetitions()
                                                        room?.place?.id?.let { standAt(it) }
                                                    }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("PLACE IT") }
                                    Spacer(Modifier.padding(4.dp))
                                    MacksieSecondaryButton(
                                        onClick = {
                                            if (busy) return@MacksieSecondaryButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.decide(
                                                        petition.id,
                                                        false,
                                                        decisionWords[petition.id] ?: "",
                                                    )
                                                }
                                                    .onSuccess {
                                                        note = null
                                                        loadPetitions()
                                                    }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("DECLINE") }
                                }
                            }
                        }
                    }
                }
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { face = CommonsFace.WALK; note = null }) { Text("BACK TO THE PLACE") }
            }
            return
        }

        CommonsFace.MINE -> {
            val mineNow = mine
            Column(Modifier.fillMaxSize().padding(24.dp)) {
                Text(
                    "MY PLACES",
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    PlacesWords.MINE_INTRO,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(12.dp))
                if (mineNow == null || mineNow.declared.isEmpty()) {
                    Text(
                        PlacesWords.MINE_EMPTY,
                        style = MaterialTheme.typography.bodyLarge,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    Text(
                        PlacesWords.NO_LEAF,
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    val homeName = tree?.place?.takeIf { it.id == mineNow.home }?.name
                        ?: room?.place?.takeIf { it.id == mineNow.home }?.name
                    Text(
                        PlacesWords.leafLine(mineNow, homeName),
                        style = MaterialTheme.typography.bodyLarge,
                        color = GoldBright,
                    )
                    Spacer(Modifier.height(12.dp))
                    LazyColumn(Modifier.weight(1f)) {
                        items(mineNow.declared) { placeId ->
                            val label = when (placeId) {
                                mineNow.home -> "Home"
                                in mineNow.roots -> "Roots"
                                else -> "Road"
                            }
                            TabletPanel(
                                modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)
                                    .clickable {
                                        face = CommonsFace.WALK
                                        note = null
                                        standAt(placeId)
                                    },
                            ) {
                                Text(
                                    placeId,
                                    style = MaterialTheme.typography.bodyLarge,
                                    color = GoldPale,
                                )
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    label,
                                    style = MaterialTheme.typography.bodySmall,
                                    color = VioletPale,
                                )
                            }
                        }
                    }
                }
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { face = CommonsFace.WALK }) { Text("BACK TO THE PLACE") }
            }
            return
        }

        CommonsFace.WALK -> Unit
    }

    Column(Modifier.fillMaxSize().padding(24.dp)) {
        Text(PlacesWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        Text(
            PlacesWords.INTRO,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
        }

        val standingTree = tree
        val standingRoom = room
        if (standingTree == null) {
            Spacer(Modifier.height(16.dp))
            Text(
                "Walking…",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else {
            // The path of stones: tap any stone to stand there.
            Spacer(Modifier.height(12.dp))
            Row(Modifier.horizontalScroll(rememberScrollState())) {
                PlacesWords.pathStones(standingTree.ancestors, standingTree.place).forEach { stone ->
                    MacksieTextButton(onClick = { if (stone.id != standingTree.place.id) standAt(stone.id) }) {
                        Text(stone.name)
                    }
                    Text(" › ", color = VioletPale)
                }
            }
            Spacer(Modifier.height(8.dp))
            Text(
                standingTree.place.name,
                style = MaterialTheme.typography.headlineMedium,
                color = GoldPale,
            )
            if (standingRoom != null) {
                Spacer(Modifier.height(4.dp))
                Text(
                    PlacesWords.roomLine(standingRoom),
                    style = MaterialTheme.typography.bodyLarge,
                    color = VioletPale,
                )
                if (standingRoom.handsRaised > 0) {
                    Spacer(Modifier.height(2.dp))
                    Text(
                        PlacesWords.handsLine(standingRoom.handsRaised),
                        style = MaterialTheme.typography.bodyMedium,
                        color = GoldBright,
                    )
                }
                Spacer(Modifier.height(2.dp))
                Text(
                    PlacesWords.memberWords(standingRoom.peopleCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(12.dp))
                Row {
                    MacksieButton(onClick = {
                        face = CommonsFace.BOARD
                        note = null
                        board = null
                        loadBoard(standingRoom.place.id)
                    }) { Text("THE BOARD") }
                    Spacer(Modifier.padding(4.dp))
                    MacksieSecondaryButton(onClick = { face = CommonsFace.MINE }) { Text("MY PLACES") }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    PlacesWords.PETITIONS_INTRO,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = {
                    face = CommonsFace.PETITIONS
                    note = null
                    loadPetitions()
                }) { Text(PlacesWords.PETITIONS_TITLE) }
                if (standingRoom.benevolence != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "This place has a Benevolence board. Neighbours help neighbours there.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = onOpenHearthstone) { Text("THE HEARTHSTONE") }
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    DirectoryWords.doorLine(standingRoom.businessesCount),
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                MacksieSecondaryButton(onClick = {
                    face = CommonsFace.BUSINESSES
                    note = null
                }) { Text("BUSINESSES") }
                val chapter = standingRoom.chapter
                if (chapter != null) {
                    Spacer(Modifier.height(16.dp))
                    Text(
                        PlacesWords.CHAPTER_TITLE,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        PlacesWords.chapterCourtLine(chapter),
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    chapter.welcomeWords?.let { words ->
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "“$words”",
                            style = MaterialTheme.typography.bodyLarge,
                            color = GoldBright,
                        )
                    }
                    Spacer(Modifier.height(4.dp))
                    Text(
                        PlacesWords.stewardLine(chapter),
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(2.dp))
                    Text(
                        PlacesWords.seatsLine(chapter),
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    val dutyWords = PlacesWords.dutyLine(chapter)
                    if (dutyWords.isNotEmpty()) {
                        Spacer(Modifier.height(2.dp))
                        Text(
                            dutyWords,
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldBright,
                        )
                    }
                    if (chapter.you.declaredHere) {
                        Spacer(Modifier.height(8.dp))
                        Row {
                            if (chapter.you.inPool) {
                                MacksieSecondaryButton(
                                    onClick = {
                                        if (busy) return@MacksieSecondaryButton
                                        busy = true
                                        scope.launch {
                                            runCatching {
                                                placesRepository.volunteer(standingRoom.place.id, false)
                                            }
                                                .onSuccess { note = null; standAt(standingRoom.place.id) }
                                                .onFailure { spokenFailure(it) }
                                            busy = false
                                        }
                                    },
                                ) { Text("STAND DOWN") }
                            } else {
                                MacksieButton(
                                    onClick = {
                                        if (busy) return@MacksieButton
                                        busy = true
                                        scope.launch {
                                            runCatching {
                                                placesRepository.volunteer(standingRoom.place.id, true)
                                            }
                                                .onSuccess { note = null; standAt(standingRoom.place.id) }
                                                .onFailure { spokenFailure(it) }
                                            busy = false
                                        }
                                    },
                                ) { Text("STAND FOR THE CHAPTER") }
                            }
                            if (chapter.memberCount >= 9) {
                                Spacer(Modifier.padding(4.dp))
                                if (chapter.you.stewardship) {
                                    MacksieSecondaryButton(
                                        onClick = {
                                            if (busy) return@MacksieSecondaryButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.standAsSteward(standingRoom.place.id, false)
                                                }
                                                    .onSuccess { note = null; standAt(standingRoom.place.id) }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("STEP DOWN AS STEWARD") }
                                } else {
                                    MacksieSecondaryButton(
                                        onClick = {
                                            if (busy) return@MacksieSecondaryButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.standAsSteward(standingRoom.place.id, true)
                                                }
                                                    .onSuccess { note = null; standAt(standingRoom.place.id) }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("STAND AS STEWARD") }
                                }
                            }
                        }
                        if (chapter.you.stewardship) {
                            Spacer(Modifier.height(8.dp))
                            MacksieTextField(singleLine = false,
                                value = welcomeDraft,
                                onValueChange = { welcomeDraft = it },
                                label = "The welcome words",
                                modifier = Modifier.fillMaxWidth(),
                            )
                            Spacer(Modifier.height(8.dp))
                            MacksieButton(
                                onClick = {
                                    if (busy) return@MacksieButton
                                    busy = true
                                    scope.launch {
                                        runCatching {
                                            placesRepository.setWelcome(standingRoom.place.id, welcomeDraft)
                                        }
                                            .onSuccess {
                                                welcomeDraft = ""
                                                note = null
                                                standAt(standingRoom.place.id)
                                            }
                                            .onFailure { spokenFailure(it) }
                                        busy = false
                                    }
                                },
                            ) { Text("SET THE WELCOME") }
                            if (chapter.memberCount >= 333) {
                                Spacer(Modifier.height(8.dp))
                                MacksieTextField(singleLine = false,
                                    value = dutyName,
                                    onValueChange = { dutyName = it },
                                    label = "A member of this place, for Hunt duty",
                                    modifier = Modifier.fillMaxWidth(),
                                )
                                Spacer(Modifier.height(8.dp))
                                Row {
                                    MacksieButton(
                                        onClick = {
                                            val target = dutyName.trim()
                                            if (target.isEmpty() || busy) return@MacksieButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.seatDuty(standingRoom.place.id, target, true)
                                                }
                                                    .onSuccess {
                                                        dutyName = ""
                                                        note = null
                                                        standAt(standingRoom.place.id)
                                                    }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("SEAT DUTY") }
                                    Spacer(Modifier.padding(4.dp))
                                    MacksieSecondaryButton(
                                        onClick = {
                                            val target = dutyName.trim()
                                            if (target.isEmpty() || busy) return@MacksieSecondaryButton
                                            busy = true
                                            scope.launch {
                                                runCatching {
                                                    placesRepository.seatDuty(standingRoom.place.id, target, false)
                                                }
                                                    .onSuccess {
                                                        dutyName = ""
                                                        note = null
                                                        standAt(standingRoom.place.id)
                                                    }
                                                    .onFailure { spokenFailure(it) }
                                                busy = false
                                            }
                                        },
                                    ) { Text("LIFT DUTY") }
                                }
                            }
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                    Text(
                        PlacesWords.LEDGER_WINDOW_TITLE,
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    if (standingRoom.ledgerWindow.isEmpty()) {
                        Text(
                            PlacesWords.LEDGER_WINDOW_EMPTY,
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    } else {
                        standingRoom.ledgerWindow.takeLast(10).forEach { entry ->
                            Text(
                                PlacesWords.ledgerWindowLine(entry),
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Spacer(Modifier.height(2.dp))
                        }
                    }
                }
                val mineNow = mine
                if (mineNow?.isHome(standingRoom.place.id) == true) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        PlacesWords.IS_HOME,
                        style = MaterialTheme.typography.bodyLarge,
                        color = GoldBright,
                    )
                } else if (PlacesWords.isDeclarable(standingRoom.place.level)) {
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = {
                            if (busy) return@MacksieButton
                            busy = true
                            scope.launch {
                                runCatching { placesRepository.declareHome(standingRoom.place.id) }
                                    .onSuccess { answer ->
                                        mine = MyPlaces(
                                            member = answer.member,
                                            home = answer.home,
                                            roots = answer.roots,
                                            road = answer.road,
                                            leaf = answer.leaf,
                                            declaredAt = mineNow?.declaredAt,
                                        )
                                        note = null
                                        standAt(standingRoom.place.id)
                                    }
                                    .onFailure { spokenFailure(it) }
                                busy = false
                            }
                        },
                    ) { Text(PlacesWords.DECLARE) }
                }
            }
            Spacer(Modifier.height(16.dp))
            if (standingTree.children.isEmpty()) {
                Text(
                    "No places stand under this one.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                LazyColumn(Modifier.weight(1f)) {
                    items(standingTree.children) { child ->
                        TabletPanel(
                            modifier = Modifier.fillMaxWidth().padding(vertical = 4.dp)
                                .clickable { standAt(child.door.id) },
                        ) {
                            Text(
                                child.door.name,
                                style = MaterialTheme.typography.bodyLarge,
                                color = GoldPale,
                            )
                            Spacer(Modifier.height(2.dp))
                            Text(
                                PlacesWords.childLine(child),
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            if (child.handsRaised > 0) {
                                Spacer(Modifier.height(2.dp))
                                Text(
                                    PlacesWords.handsLine(child.handsRaised),
                                    style = MaterialTheme.typography.bodySmall,
                                    color = GoldBright,
                                )
                            }
                        }
                    }
                }
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onBack) { Text("BACK") }
    }
}
