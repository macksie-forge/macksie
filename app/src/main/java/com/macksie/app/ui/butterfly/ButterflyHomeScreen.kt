package com.macksie.app.ui.butterfly
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.mutableStateMapOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.boards.BoardDetail
import com.macksie.app.boards.BoardSummary
import com.macksie.app.boards.BoardsRepository
import com.macksie.app.data.MessageRepository
import com.macksie.app.mail.MailInbox
import com.macksie.app.mail.MailLetter
import com.macksie.app.mail.MailRepository
import com.macksie.app.mail.MailWire
import com.macksie.app.mail.MailWords
import com.macksie.app.seeds.SeedsRepository
import com.macksie.app.table.TableRepository
import com.macksie.app.familymode.FamilyMode
import com.macksie.app.familymode.FamilyStanding
import com.macksie.app.familymode.FamilyWorldRepository
import com.macksie.app.familymode.KidWorld
import com.macksie.app.data.db.MessageEntity
import com.macksie.app.talk.VoiceRecorder
import com.macksie.app.ui.beacon.BeaconScreen
import com.macksie.app.ui.openworld.PublicRoom
import com.macksie.app.ui.openworld.PublicRoomScreen
import com.macksie.app.ui.play.PlayScreen
import com.macksie.app.ui.wake.WakeScreen
import com.macksie.app.ui.invite.InviteScreen
import com.macksie.app.ui.table.RoundTableScreen
import com.macksie.app.ui.theme.GardenPrimaryButton
import com.macksie.app.ui.theme.GlassVioletTop
import com.macksie.app.ui.theme.Hairline
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.IndigoDeep
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import java.io.File
import kotlinx.coroutines.delay
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.map
import kotlinx.coroutines.flow.flatMapLatest
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/**
 * The member home's standing words for the butterfly grid
 * (founder wording order 2026-12-01: the grid's heading is its
 * fancy name, Via Lactea — never "Your butterfly"; the desktop
 * home took the same heading in the sibling tree, f9765c4).
 * The plain explaining sentence under the grid stays
 * word-for-word, as the desktop ruling kept its own.
 */
object ButterflyHomeWords {
    /** The grid's heading: the fancy name, as ordered. */
    const val GRID_HEADING = "Via Lactea"

    /** The plain sentence standing with the grid, kept whole. */
    const val GRID_SENTENCE = "33 spaces. Choose one."
}

/** A named space in the butterfly. Most spaces are still empty by design. */
data class ModuleSlot(val name: String, val note: String)

object Modules {
    val byCell: Map<Int, ModuleSlot> = mapOf(
        1 to ModuleSlot("TALK", "Words between the two of you, carried home through the door."),
        2 to ModuleSlot("MAIL", "Your letters, carried home through the door."),
        3 to ModuleSlot("PLAY", "The Melee Arcade — your shelves, on every screen you own."),
        4 to ModuleSlot("KNOW", "The commons of things worth knowing."),
        5 to ModuleSlot("GIFTS", "Your three answers, as first given, and the boards they founded."),
        6 to ModuleSlot("INVITE", "The tree grows by your hand."),
        7 to ModuleSlot("PHOTOS", "The house's pictures — the same shelf your computers keep, and a door that strips a new picture's location marks."),
        8 to ModuleSlot("THE HERALD", "The Herald's room: news from named sources, the Soapbox column, and the Podcast Room — voices you shelve yourself."),
        9 to ModuleSlot("THE LIBRARY", "The knight's shelf of free works, read at their own sources."),
        12 to ModuleSlot("THE PLAZA", "The town square — sealed work stands here where everyone can see it."),
        14 to ModuleSlot("THE COMMONS", "The common ground — every place's chapter stands here: its board, its steward, its raised hands."),
        15 to ModuleSlot("SHOPS", "Every member's shop, and Pulse — the announcements of the shops you follow, newest first, nothing boosted."),
        16 to ModuleSlot("MEETINGS", "Gatherings: one-to-one calls and rooms of many. A meeting is never recorded."),
        10 to ModuleSlot("THE ROOMS", "Chatrooms — many voices in one room, talking as it happens."),
        13 to ModuleSlot("THE TABLE", "Where bad things are judged. Sit if you will judge."),
        17 to ModuleSlot("THE FORGE", "The code workshop: projects kept in Macksie's own git hosting — branches, the history of changes, and files, read in the open. Looking only; nothing here can be changed."),
        18 to ModuleSlot("THE WORKBENCH", "Your work home: your posts on the Work Board in every state, the record of work you have done, the Papers — your private papers and your signed agreements — and your houses, the named businesses you hold."),
        19 to ModuleSlot("THE LEDGER", "Your money face: what is owed to you, and what you owe, in piles and in lists. No money moves in the app — a paid mark says the money went in the world."),
        20 to ModuleSlot("THE STRINGS", "Harp's strings — the music house: sounding stones, played where they stand."),
        21 to ModuleSlot("THE FAIR", "Members sell spare room on their own computers here. You pay the member, not the kingdom."),
        11 to ModuleSlot("THE IVY", "The climbing showcase: moving pictures placed in the open — and the Channels, your own television."),
        22 to ModuleSlot("DU", "The fairy's post. She showed you this house; she sits here still."),
        24 to ModuleSlot("THE WATCHPOST", "The first of the sensing three: the house's watch — what its devices notice, kept plain. Nothing stands here yet."),
        25 to ModuleSlot("THE BEACON", "Presence with no internet. Hear who is near, and be heard."),
        26 to ModuleSlot("THE WAKE", "An ear for words that land while Talk is closed. Open it if you will be knocked for."),
        27 to ModuleSlot("THE SENTRY", "Location sharing — where your people are, and who can see where you are. Off until you turn it on; only your circle ever sees. Sentry's camera is not built yet; this room is the sharing."),
        28 to ModuleSlot("THE ROAD", "Full navigation from your own region packs — a real map, a voice, the way there and back. Offline, and the road never phones a cloud."),
        29 to ModuleSlot("MEET", "The room for finding people — two shelves, courting and kindred, and the ladder between strangers."),
        23 to ModuleSlot("THE FIELD", "The GPS game: waystones of time, talent and treasure, a compass that finds a friend, and flowers where the kingdom has walked."),
        30 to ModuleSlot("ALL APPS", "Every app on this phone, on one shelf — seek, and open. The phone's own doors, kept beside the butterfly's."),
        31 to ModuleSlot("THE WALL", "The Kit Wall — take a kit down, hang it in a space, give it back. The Seed hangs here too."),
        32 to ModuleSlot("FILES", "The house strongbox: your files, folder by folder — the same tree your computers keep."),
        ButterflyLayout.CENTRE to ModuleSlot("THE CENTRE", "You — your mark, your name, your keys and devices. The circle in the middle is Heaven and Hell."),
    )

    fun slotFor(cell: Int): ModuleSlot =
        byCell[cell] ?: ModuleSlot("Space $cell", "An empty space. A module will live here.")
}

@OptIn(kotlinx.coroutines.ExperimentalCoroutinesApi::class)
class ButterflyHomeViewModel(
    private val accountName: String,
    private val messages: MessageRepository,
    private val seeds: SeedsRepository,
    private val boardsRepo: BoardsRepository,
    private val table: TableRepository,
    private val mailRepo: MailRepository,
    private val member: com.macksie.app.data.MemberRepository,
    private val bondRepo: com.macksie.app.bond.BondRepository? = null,
    private val familyWorld: FamilyWorldRepository? = null,
    private val wallRepo: com.macksie.app.wall.WallRepository? = null,
    private val arrangementRepo: com.macksie.app.arrangement.ArrangementRepository? = null,
) : ViewModel() {

    /** THE WALL (Kit Wall W1): the installed kit set, standing
     *  in the wall repository (the full kingdom set until a
     *  road answers — the Core's default is all-installed).
     *  Refreshed when the home is created; a stopped road
     *  leaves the standing set unchanged, never invents one.
     *  The §2.2 shelves read this set: a kit that is not in
     *  it has its room's door replaced by its shelf. */
    val installedKits: StateFlow<Set<String>> =
        wallRepo?.installedKits
            ?: kotlinx.coroutines.flow.MutableStateFlow(
                com.macksie.app.wall.WallRepository.DEFAULT_INSTALLED,
            )

    /** THE ARRANGEMENT (Modules Plan Wave 1, the drawing
     *  half): the member's layout file, read once from the
     *  Core's arrangement road. A stopped road — or no road
     *  wired — leaves the house set standing, and the
     *  butterfly draws exactly as it always has. This lane
     *  only draws: arranging is made at the desktop's door. */
    var arrangement by mutableStateOf(com.macksie.app.arrangement.Arrangement.HOUSE)
        private set

    /** WAVE 3: the device view the arrangement read answered
     *  — the shared truth beside the effective one, and
     *  whether this phone's own copy stands. The grid and
     *  the list draw [arrangement], which IS the view's
     *  effective truth; the Centre's note reads the standing
     *  from here and tells it true. Null until a road
     *  answers (and forever, when no road is wired): no
     *  copy is claimed before one is read. */
    var arrangementDeviceView by mutableStateOf<com.macksie.app.arrangement.ArrangementDeviceView?>(null)
        private set

    /** The kit directory the drawing reads (kit id -> the
     *  kit's name), from the Wall shelf. A kit the directory
     *  does not know hangs nothing. */
    var kitNames by mutableStateOf<Map<String, String>>(emptyMap())
        private set

    /** Every space as the drawing reads it: the canonical
     *  name of the module the member's layout has put at the
     *  space, with the arrangement laid over it. */
    fun resolvedSpaces(): List<com.macksie.app.arrangement.ResolvedSpace> =
        com.macksie.app.arrangement.ArrangementResolve.resolve(
            arrangement,
            (1..33).associateWith { cell ->
                val slot = Modules.slotFor(moduleAt(cell))
                slot.name to slot.note
            },
            kitNames,
        )

    /** One space as the drawing reads it. */
    fun resolvedAt(cell: Int): com.macksie.app.arrangement.ResolvedSpace? =
        resolvedSpaces().firstOrNull { it.n == cell }

    init {
        val repo = wallRepo
        if (repo != null) {
            viewModelScope.launch { repo.refreshInstalled() }
            viewModelScope.launch {
                runCatching { repo.shelf() }.getOrNull()?.let { shelf ->
                    kitNames = shelf.kits.associate { it.id to it.name }
                }
            }
        }
        val arrangementRoad = arrangementRepo
        if (arrangementRoad != null) {
            viewModelScope.launch {
                runCatching { arrangementRoad.deviceView() }.getOrNull()?.let { view ->
                    arrangementDeviceView = view
                    arrangement = view.effective
                }
            }
        }
    }

    /** The member's bond standing (item (c)): the Talk ceremony
     *  card reads how a proposal stands from here — GET /bond is
     *  the authority, never the thread. */
    var bondStanding by mutableStateOf<com.macksie.app.bond.BondStanding?>(null)
        private set

    fun loadBond() {
        val repo = bondRepo ?: return
        viewModelScope.launch {
            runCatching { repo.standing() }.getOrNull()?.let { bondStanding = it }
        }
    }

    /** A spoken note from the knock road (PULSE.md §5). */
    var knockNote by mutableStateOf<String?>(null)
        private set

    var knockBusy by mutableStateOf(false)
        private set

    /** Knock for restoration: the demoted member's own words,
     *  opening the case that judges the demotion itself. The
     *  Core's answer is shown whole, in its own words. */
    fun knockForRestoration(words: String) {
        val text = words.trim()
        if (text.isEmpty() || knockBusy) return
        knockBusy = true
        viewModelScope.launch {
            runCatching { member.knockForRestoration(text) }.fold(
                onSuccess = { knockNote = it },
                onFailure = { knockNote = it.message ?: "The knock could not be spoken." },
            )
            runCatching { member.meFacts() }.getOrNull()?.let { facts = it }
            knockBusy = false
        }
    }

    /** Answer the standing proposal (the ceremony's YES / NO). */
    fun answerProposal(yes: Boolean) {
        val repo = bondRepo ?: return
        viewModelScope.launch {
            runCatching { repo.proposeAnswer(yes) }
            loadBond()
        }
    }

    /** The signed-in member's own name (the centre wears it). */
    val memberName: String = accountName

    /** The test world has exactly two people; the counterpart is the other one. */
    val counterpart: String = if (accountName == "dame") "knight" else "dame"

    // ---- THE FAMILY VERSION (KIDS-MODE §2) ----

    /** The member's family standing, read from the Core: a kid
     *  account renders the walled butterfly; a parent's linked
     *  kids stand behind MY FAMILY's dashboard. Null until read —
     *  the grown-up grid stands until the Core names the kid, and
     *  a stopped server simply leaves it standing. */
    var familyStanding by mutableStateOf<FamilyStanding?>(null)
        private set

    val isKid: Boolean get() = familyStanding?.isKid == true

    /** The kid's world for the pickers: family + approved friends. */
    var kidWorld by mutableStateOf<KidWorld?>(null)
        private set

    /** A spoken note from the Talk road: a refusal, shown whole. */
    var talkNote by mutableStateOf<String?>(null)
        private set

    init {
        viewModelScope.launch {
            val repo = familyWorld ?: return@launch
            runCatching { repo.standing() }.getOrNull()?.let { standing ->
                familyStanding = standing
                if (standing.isKid) {
                    runCatching { repo.kidWorld() }.getOrNull()?.let { world ->
                        kidWorld = world
                        val names = world.pickerNames(accountName)
                        if (talkContact !in names) {
                            names.firstOrNull()?.let { selectTalkContact(it) }
                        }
                    }
                }
            }
        }
    }

    /** THIS FEELS BAD, from any kid surface (§5): the tap is the
     *  report — the stone's first words, or the Core's refusal,
     *  come back whole. */
    fun makeReport(
        subjectKind: String,
        subjectRef: String,
        why: String?,
        onResult: (String) -> Unit,
    ) {
        val repo = familyWorld ?: return
        viewModelScope.launch {
            runCatching { repo.makeReport(subjectKind, subjectRef, why) }.fold(
                onSuccess = { report -> onResult(FamilyMode.stoneWords(report.state)) },
                onFailure = { onResult(it.message ?: "The report could not be sent.") },
            )
        }
    }

    var selected by mutableStateOf<Int?>(null)
        private set

    /** The spaces the member's placement woke first (empty until
     *  the Core answers with a placement — a stopped server simply
     *  leaves the butterfly unlit, never broken). */
    var litSpaces by mutableStateOf<Set<Int>>(emptySet())
        private set

    /** ONE-BUTTERFLY: the member's own arrangement (empty = canonical). */
    var layoutMap by mutableStateOf<Map<Int, String>>(emptyMap())
        private set

    /** The centre's facts: the jewel, the carried road, the giving. */
    var facts by mutableStateOf<com.macksie.app.data.MemberFacts?>(null)
        private set

    var placementNote by mutableStateOf<com.macksie.app.seeds.Placement?>(null)
        private set

    /** The space lifted in tend mode, if any. */
    var tending by mutableStateOf<Int?>(null)
        private set

    /** The member's pinned phone apps (launcher Slice C): space
     *  -> package name, the account's own tending, read from the
     *  same /me as the layout. A pin veils a space's module face
     *  (the module itself never moves); a tap on a veiled space
     *  launches the app. */
    var pinsMap by mutableStateOf<Map<Int, String>>(emptyMap())
        private set

    /** Pin an app to a space. An app stands on ONE space: pinning
     *  it elsewhere moves it. The whole map is saved at once, the
     *  Core's shape — and a refusal reloads the Core's truth. */
    fun pinApp(space: Int, packageName: String) {
        if (!com.macksie.app.launcher.PinSpaces.canPin(space)) return
        if (!com.macksie.app.launcher.PinSpaces.isPackageNameLike(packageName)) return
        val next = pinsMap.filterValues { it != packageName }.toMutableMap()
        next[space] = packageName
        pinsMap = next
        viewModelScope.launch {
            runCatching { member.savePins(next) }.fold(
                onSuccess = { pinsMap = it },
                onFailure = {
                    runCatching { member.meFacts() }.getOrNull()?.let { pinsMap = it.pins }
                },
            )
        }
    }

    /** Strike a space's pin; the module face stands again. */
    fun unpinApp(space: Int) {
        if (!pinsMap.containsKey(space)) return
        val next = pinsMap.toMutableMap()
        next.remove(space)
        pinsMap = next
        viewModelScope.launch {
            runCatching { member.savePins(next) }.fold(
                onSuccess = { pinsMap = it },
                onFailure = {
                    runCatching { member.meFacts() }.getOrNull()?.let { pinsMap = it.pins }
                },
            )
        }
    }

    /** Which module lives at a space, under the member's layout. */
    fun moduleAt(cell: Int): Int = layoutMap[cell]?.toIntOrNull() ?: cell

    /** Long-press: lift a space's module (22 and 33 refuse). */
    fun tendArm(cell: Int) {
        if (cell == 22 || cell == ButterflyLayout.CENTRE) return
        if (isKid && FamilyMode.state(moduleAt(cell)) == FamilyMode.State.ABSENT) return
        tending = cell
        select(cell)
    }

    /** In tend mode, a tap drops the lifted module here (a swap). */
    fun tendTap(cell: Int) {
        val from = tending ?: return
        if (cell == from) {
            tending = null
            return
        }
        if (cell == 22 || cell == ButterflyLayout.CENTRE) return
        val a = moduleAt(from)
        val b = moduleAt(cell)
        tending = null
        if (a == b) return
        val next = layoutMap.toMutableMap()
        next[from] = b.toString()
        next[cell] = a.toString()
        layoutMap = next
        select(cell)
        viewModelScope.launch { runCatching { member.saveLayout(next) } }
    }

    fun tendDone() {
        tending = null
    }

    init {
        viewModelScope.launch {
            runCatching { seeds.placement() }.getOrNull()?.let { placement ->
                litSpaces = placement.firstSpaces.toSet()
                placementNote = placement
            }
        }
        viewModelScope.launch {
            runCatching { member.meFacts() }.getOrNull()?.let { loaded ->
                facts = loaded
                if (loaded.layout.isNotEmpty()) layoutMap = loaded.layout
                pinsMap = loaded.pins
            }
        }
    }

    /** A spoken note from the claim door (laid, refused, unreachable). */
    var claimNote by mutableStateOf<String?>(null)
        private set

    var claimBusy by mutableStateOf(false)
        private set

    /**
     * Lay a Granted Bridge claim on this member's account, after
     * entry (Slice 4's second road): the troll who was granted but
     * activated without the note — or was handed it later — pastes
     * the `mkc1.` token at the centre, and the Core spends it onto
     * their account. Once only: a member carries one road.
     */
    fun layClaim(token: String) {
        if (claimBusy) return
        claimBusy = true
        claimNote = null
        viewModelScope.launch {
            runCatching { member.layClaim(token) }.fold(
                onSuccess = { road ->
                    claimNote =
                        "Your road stands at the centre now — you came as ${road.mask ?: "a mask of standing"}, and the Table let you in."
                    runCatching { member.meFacts() }.getOrNull()?.let { loaded ->
                        facts = loaded
                        if (loaded.layout.isNotEmpty()) layoutMap = loaded.layout
                        pinsMap = loaded.pins
                    }
                },
                onFailure = { claimNote = it.message ?: "The claim could not be laid." },
            )
            claimBusy = false
        }
    }

    /** The founded seed boards, once read (null while unread). */
    var boardList by mutableStateOf<List<BoardSummary>?>(null)
        private set

    /** The board open in the KNOW space, if any. */
    var openBoard by mutableStateOf<BoardDetail?>(null)
        private set

    /** A spoken note from the board road (posted, held, refused). */
    var boardNote by mutableStateOf<String?>(null)
        private set

    /** A board post is being carried home. */
    var boardBusy by mutableStateOf(false)
        private set

    fun loadBoards() {
        viewModelScope.launch {
            boardList = runCatching { boardsRepo.boards() }.getOrNull() ?: emptyList()
        }
    }

    fun openBoard(topicId: String) {
        boardNote = null
        viewModelScope.launch {
            openBoard = runCatching { boardsRepo.board(topicId) }.getOrNull()
        }
    }

    fun closeBoard() {
        openBoard = null
        boardNote = null
    }

    /** Speak on the open board. The answer stands on the
     *  re-read — a post born held says so in plain words —
     *  and a refusal is shown in the Core's own sentence,
     *  whole. */
    fun postToBoard(body: String, parentPostId: String? = null) {
        val detail = openBoard ?: return
        if (boardBusy) return
        boardBusy = true
        boardNote = null
        viewModelScope.launch {
            runCatching { boardsRepo.post(detail.summary.topicId, body, parentPostId) }.fold(
                onSuccess = { post ->
                    boardNote = if (post.held) {
                        "Your words stand held. Only you can see them until the Table places them."
                    } else {
                        null
                    }
                    openBoard = runCatching { boardsRepo.board(detail.summary.topicId) }.getOrNull() ?: detail
                },
                onFailure = { boardNote = it.message ?: "The board road is closed just now." },
            )
            boardBusy = false
        }
    }

    /** The inbox as last read (null while unread). */
    var mailInbox by mutableStateOf<MailInbox?>(null)
        private set

    /** The letter open in the MAIL space, if any. */
    var openLetter by mutableStateOf<MailLetter?>(null)
        private set

    /** A spoken note from the mail road (sent, refused, unreachable). */
    var mailNote by mutableStateOf<String?>(null)
        private set

    /** The folder the letter list stands in: "INBOX" or "Sent". */
    var mailFolder by mutableStateOf("INBOX")
        private set

    /** A reply's ready-made address and subject, set by
     *  [startReply]; the nonce re-keys the composer's fields. */
    var mailReplyTo by mutableStateOf("")
        private set
    var mailReplySubject by mutableStateOf("")
        private set
    var mailReplyNonce by mutableStateOf(0)
        private set

    fun loadMail(folder: String = mailFolder) {
        mailFolder = folder
        viewModelScope.launch {
            mailInbox = runCatching { mailRepo.inbox(folder) }.getOrElse {
                mailNote = it.message ?: MailWords.ROAD_CLOSED
                MailInbox(mailSet = false, address = null, letters = emptyList(), folder = folder)
            }
        }
    }

    fun openMailLetter(uid: Long) {
        viewModelScope.launch {
            runCatching { mailRepo.letter(uid, mailFolder) }.fold(
                onSuccess = { letter ->
                    openLetter = letter
                    loadMail() // the read marked it seen; the list should say so
                },
                onFailure = { mailNote = it.message ?: "That letter could not be read." },
            )
        }
    }

    fun closeMailLetter() {
        openLetter = null
    }

    /** Stand the composer ready to answer [letter]: the road back
     *  to its sender, its subject with the one plain prefix. */
    fun startReply(letter: MailLetter) {
        mailReplyTo = MailWire.replyAddress(letter.from)
        mailReplySubject = MailWire.replySubject(letter.subject)
        openLetter = null
        if (mailFolder != "INBOX") loadMail("INBOX")
        mailReplyNonce++
    }

    /** Send a letter; [onResult] hears true only when the letter
     *  is on the road, so the composer keeps its draft on a
     *  refusal (the boards precedent) and clears it on a send. */
    fun sendMail(to: String, subject: String, body: String, onResult: (Boolean) -> Unit = {}) {
        val address = to.trim()
        if (address.isEmpty() || body.isBlank()) {
            onResult(false)
            return
        }
        viewModelScope.launch {
            val sent = runCatching { mailRepo.send(address, subject.trim(), body) }
            mailNote = sent.fold(
                onSuccess = { MailWords.SENT_NOTE },
                onFailure = { it.message ?: "The letter could not be sent." },
            )
            onResult(sent.isSuccess)
        }
    }

    /**
     * The Talk messages the Round Table has removed, by Core
     * message id — read from the Table's public record, so a
     * verdict reaches this thread as soon as the Table's poll
     * does. The words themselves stay in the phone's own record
     * (Talk's record lives on the device); what changes is what
     * the thread SHOWS: the marker, not the words.
     */
    val removedMessageIds: StateFlow<Set<Long>> = table.observeTable()
        .map { snapshot ->
            snapshot?.cases
                ?.filter { it.status == "removed" }
                ?.map { it.messageId }
                ?.toSet()
                ?: emptySet()
        }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptySet())

    /** Bring words before the Table; the spoken result is handed
     *  back for the panel to show where the flag was raised. */
    fun flagMessage(messageId: Long, onResult: (String) -> Unit) {
        if (isKid) {
            // THIS FEELS BAD (§5): in the family version the flag
            // is a kid report on this talk — the tap is complete,
            // and the reported talk becomes visible to the
            // grown-up, exactly as the honesty screen says.
            makeReport("talk", talkContact, null, onResult)
            return
        }
        viewModelScope.launch {
            val note = runCatching { table.flag(messageId) }.fold(
                onSuccess = { "Brought. The Table will judge." },
                onFailure = { error -> error.message ?: "The Table could not be reached." },
            )
            onResult(note)
        }
    }

    /** Who the Talk thread stands with. For a grown-up this is
     *  the counterpart, as it always was; in the family version
     *  the kid picks from their world (family + approved
     *  friends), and the thread follows the pick. */
    var talkContact by mutableStateOf(counterpart)
        private set

    private val talkContactFlow = kotlinx.coroutines.flow.MutableStateFlow(counterpart)

    fun selectTalkContact(name: String) {
        if (name == talkContact) return
        talkContact = name
        talkContactFlow.value = name
        viewModelScope.launch {
            messages.ensureContact(
                accountName = name,
                displayName = name.replaceFirstChar { it.uppercase() },
            )
        }
    }

    val thread: StateFlow<List<MessageEntity>> = talkContactFlow
        .flatMapLatest { contact -> messages.observeThread(contact) }
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), emptyList())

    fun select(cell: Int) {
        selected = cell
    }

    fun ensureCounterpart() {
        viewModelScope.launch {
            messages.ensureContact(
                accountName = talkContact,
                displayName = talkContact.replaceFirstChar { it.uppercase() },
            )
        }
    }

    fun send(body: String, vanishAfterSeconds: Long? = null) {
        val text = body.trim()
        if (text.isEmpty()) return
        // The family version never lights a fuse (KIDS-MODE.md
        // §2, space 1): a kid's send goes out unfused whatever
        // the caller asks, and the Core would refuse it anyway.
        val fuse = if (isKid) null else vanishAfterSeconds
        viewModelScope.launch {
            runCatching { messages.send(talkContact, text, fuse) }.onFailure { error ->
                // The Core's refusal, whole (the family contact
                // rule speaks at send): never swallowed.
                if (error is com.macksie.app.talk.HttpMessagesRepository.HttpFailure) {
                    talkNote = error.message
                }
            }
        }
    }

    fun sendVoice(audioFile: File) {
        viewModelScope.launch {
            runCatching { messages.sendVoice(talkContact, audioFile, VoiceRecorder.MIME) }
                .onFailure { error ->
                    if (error is com.macksie.app.talk.HttpMessagesRepository.HttpFailure) {
                        talkNote = error.message
                    }
                }
        }
    }

    /** Bring a received note's recording home so it can be heard. */
    fun ensureMedia(message: MessageEntity) {
        if (message.mediaId == null) return
        viewModelScope.launch { messages.mediaFile(message) }
    }
}

@Composable
fun ButterflyHomeScreen() {
    val app = LocalContext.current.applicationContext as MacksieApp
    val session by app.sessionManager.session.collectAsState()
    val accountName = session?.accountName ?: ""
    val vm: ButterflyHomeViewModel = viewModel(
        key = accountName,
        factory = viewModelFactory {
            initializer { ButterflyHomeViewModel(accountName, app.messageRepository, app.seedsRepository, app.boardsRepository, app.tableRepository, app.mailRepository, app.memberRepository, app.bondRepository, app.familyWorldRepository, app.wallRepository, app.arrangementRepository) }
        },
    )

    // THE WALL (Kit Wall W1): the installed kit set the
    // §2.2 shelves read — collected here so both the room
    // doors (the Channels, through PublicRoomScreen) and the
    // grid panels below see the standing set.
    val installedKits by vm.installedKits.collectAsState()

    // The Round Table stands off the grid: the centre circle
    // already keeps its own space (THE CENTRE), so the Table is
    // entered by its own named door below the grid.
    var atTable by remember { mutableStateOf(false) }
    if (atTable) {
        RoundTableScreen(onBack = { atTable = false })
        return
    }

    // MY DEVICES + MY FAMILY stand off the centre (item (g)):
    // the centre face names them, these are their rooms.
    var atDevices by remember { mutableStateOf(false) }
    if (atDevices) {
        com.macksie.app.ui.devices.DevicesScreen(onBack = { atDevices = false })
        return
    }

    var atFamily by remember { mutableStateOf(false) }
    if (atFamily) {
        com.macksie.app.ui.family.FamilyScreen(onBack = { atFamily = false })
        return
    }

    // MY LISTS stands off the centre too (item (i)): the
    // member's own day-book — in BOTH modes, a kid's lists
    // are the kid's own private business.
    var atLists by remember { mutableStateOf(false) }
    if (atLists) {
        com.macksie.app.ui.planner.PlannerScreen(onBack = { atLists = false })
        return
    }

    // MY CONTACTS stands off the centre beside MY LISTS
    // (run 9, Lane A wave 2): the member's own private
    // address book, and the phone-book import.
    var atContacts by remember { mutableStateOf(false) }
    if (atContacts) {
        com.macksie.app.ui.contacts.ContactsScreen(onBack = { atContacts = false })
        return
    }

    // A reminder notification's tap raises the planner pulse:
    // MY LISTS opens over the grid.
    val plannerPulse by app.plannerPulse.collectAsState()
    LaunchedEffect(plannerPulse) {
        if (plannerPulse > 0) atLists = true
    }

    // NOTIFICATIONS stands beside MY LISTS at the centre (run 7):
    // the member's own inbox — in both modes, like the lists.
    var atNotifications by remember { mutableStateOf(false) }
    // The door's unread count (run 8): read from the same list
    // the inbox shows, and read again whenever the inbox closes,
    // so the door and the inbox always agree.
    var notificationsUnread by remember { mutableStateOf(0) }
    LaunchedEffect(atNotifications) {
        if (!atNotifications) {
            runCatching { app.notificationsRepository.list() }.getOrNull()?.let {
                notificationsUnread =
                    com.macksie.app.notifications.NotificationsWords.unreadCount(it)
            }
        }
    }
    if (atNotifications) {
        com.macksie.app.ui.notifications.NotificationsScreen(
            onBack = { atNotifications = false },
            onOpenTalk = { other ->
                atNotifications = false
                vm.selectTalkContact(other)
                vm.select(1)
            },
            onOpenPlanner = {
                atNotifications = false
                atLists = true
            },
        )
        return
    }

    // The invite stands beside the Table: another named door below
    // the grid, where a member gives one of their two invites.
    var atInvite by remember { mutableStateOf(false) }
    if (atInvite) {
        InviteScreen(onBack = { atInvite = false })
        return
    }

    // The beacon stands beside the invite: presence with no internet,
    // heard on the local network alone.
    var atBeacon by remember { mutableStateOf(false) }
    if (atBeacon) {
        BeaconScreen(accountName = accountName, onBack = { atBeacon = false })
        return
    }

    // The arcade stands beside the beacon: space 3 (PLAY) made
    // real — the member's own shelves on this node, served by the
    // home Core the way RetroDECK serves them on the desk.
    var atPlay by remember { mutableStateOf(false) }
    if (atPlay) {
        val app = LocalContext.current.applicationContext as MacksieApp
        PlayScreen(repository = app.playRepository, onBack = { atPlay = false })
        return
    }

    // GAME SAVES stands beside the arcade (run 15): the member's
    // wired games and their synced progress, on the home Core.
    var atSaves by remember { mutableStateOf(false) }
    if (atSaves) {
        com.macksie.app.ui.saves.SavesScreen(onBack = { atSaves = false })
        return
    }

    // The wake stands beside the beacon: the ear that hears a
    // word knock while Talk is closed.
    var atWake by remember { mutableStateOf(false) }
    if (atWake) {
        WakeScreen(onBack = { atWake = false })
        return
    }

    // Lantern (Run #3, Lane 4): the built-in browser. It stands
    // off the All-Apps space (30) below — the drawer of apps is
    // where a browser belongs on the grid — and its room is a
    // separate window that carries no Macksie sign-in of its own.
    // Harp (Run #4, Lane 2): the member's own music and podcasts,
    // wired to the Core's Harp — it stands beside the public Harp
    // room (the Table's sounding stones), which keeps its own door.
    var atHarp by remember { mutableStateOf(false) }
    if (atHarp) {
        com.macksie.app.ui.harp.HarpScreen(
            repository = app.harpRepository,
            playerHost = app.playerHost,
            onBack = { atHarp = false },
            commentsRepository = app.threadCommentsRepository,
        )
        return
    }

    var atLantern by remember { mutableStateOf(false) }
    if (atLantern) {
        com.macksie.app.ui.lantern.LanternScreen(
            onBack = { atLantern = false },
            proxyRepository = remember { com.macksie.app.lantern.LanternRepository(app.sessionManager) },
        )
        return
    }

    // Meet stands beside the rooms (space 29, sign ♡): the member
    // enters with the pass the Core mints; the bond panel stands
    // at the room's head.
    var atMeet by remember { mutableStateOf(false) }
    if (atMeet) {
        com.macksie.app.ui.meet.MeetScreen(
            meetRepository = app.meetRepository(memberKey = true),
            bondRepository = app.bondRepository,
            isMember = true,
            playerHost = app.playerHost,
            onBack = { atMeet = false },
        )
        return
    }

    // The Field stands beside the rooms (space 23, sign ❖):
    // the GPS game — waystones, the rendezvous, the bloom —
    // under the Sentry's consent, which the room itself can
    // light.
    var atField by remember { mutableStateOf(false) }
    if (atField) {
        com.macksie.app.ui.game.GameScreen(
            repository = app.gameRepository,
            locationController = app.locationController,
            packStore = app.navPackStore,
            onBack = { atField = false },
        )
        return
    }

    // The Sentry stands beside the wake, in the sensing cluster
    // (24–27): where the member's people are, and who can see
    // where the member is — off until the member's own hand
    // turns it on.
    var atLocation by remember { mutableStateOf(false) }
    if (atLocation) {
        com.macksie.app.ui.location.LocationScreen(onBack = { atLocation = false })
        return
    }

    // The Road stands beside the Sentry, in the sensing cluster
    // (24–28): where the member's people are, and the way to
    // anywhere the packs know — driven from this phone alone.
    var atRoad by remember { mutableStateOf(false) }
    if (atRoad) {
        com.macksie.app.ui.nav.NavScreen(onBack = { atRoad = false }, familyMode = vm.isKid)
        return
    }

    // PHOTOS, FILES and MUSIC stand beside the rooms (spaces
    // 7 + 32, signs ◫ + ▦ + ♪): the house library's three
    // shelves, over the sync the house already keeps
    // (PHOTOS-AND-FILES.md).
    var atPhotos by remember { mutableStateOf(false) }
    if (atPhotos) {
        com.macksie.app.ui.library.PhotosScreen(
            libraryRepository = app.libraryRepository,
            onBack = { atPhotos = false },
            familyMode = vm.isKid,
        )
        return
    }
    var atFiles by remember { mutableStateOf(false) }
    if (atFiles) {
        com.macksie.app.ui.library.FilesScreen(
            libraryRepository = app.libraryRepository,
            onBack = { atFiles = false },
        )
        return
    }
    var atMusic by remember { mutableStateOf(false) }
    if (atMusic) {
        com.macksie.app.ui.library.MusicScreen(
            libraryRepository = app.libraryRepository,
            playerHost = app.playerHost,
            onBack = { atMusic = false },
        )
        return
    }

    // THE SHOPS stands beside the rooms (space 15, sign ⤒):
    // every open shop, the keeper's own face, and the Pulse.
    var atShops by remember { mutableStateOf(false) }
    if (atShops) {
        com.macksie.app.ui.shop.ShopsScreen(
            shopRepository = app.shopRepository,
            trollShopRepository = app.trollShopRepository,
            memberRepository = app.memberRepository,
            isMember = true,
            trollKeyName = null,
            onBack = { atShops = false },
        )
        return
    }

    // THE WORK BOARD + MY WORK stand beside the rooms (item
    // (h), slice W1): the board is the place board's standing
    // section, reached from the Plaza's panel (space 14); MY
    // WORK is the member's own work home on the Workbench
    // (space 18). Family accounts have no Work Board at all —
    // its doors below are hidden wherever /me names the family
    // standing, and the Core's family sentence is the backstop.
    // THE HEARTHSTONE stands beside the rooms (BENEVOLENCE.md
    // §7, slice B1): space 5's room — its home, the board, the
    // composer, MY HAND, and the Book. Family accounts never
    // see its door: the kid branch at space 5 stands as it
    // always has, and the Core's family sentence is the
    // backstop on every road.
    var atHearthstone by remember { mutableStateOf(false) }
    if (atHearthstone) {
        com.macksie.app.ui.benevolence.HearthstoneScreen(
            benevolenceRepository = app.benevolenceRepository,
            boardsRepository = app.boardsRepository,
            myName = accountName,
            onOpenTalk = { other ->
                atHearthstone = false
                vm.selectTalkContact(other)
                vm.select(1)
            },
            onBack = { atHearthstone = false },
            packStore = app.navPackStore,
            gameRepository = app.gameRepository,
        )
        return
    }
    // THE COMMONS stands beside the rooms (COMMONS-WORLD.md
    // Slice 1, the app half): the place browser, reached by
    // its door on the Plaza panel (space 14) beside the Work
    // Board door, under the same grown-up guard. Its
    // Benevolence door opens the Hearthstone face.
    // THE FAIR stands beside the rooms (COMPUTE-AND-STORAGE-
    // MARKET.md §2 + §4, slice S1): space 21's room — the
    // board, MY OFFER, and MY CONTRACTS. Family accounts
    // never see its door: space 21 is ABSENT in the family
    // version (the grid's plain-lattice rule), and the
    // Core's family sentence is the backstop on every road.
    var atFair by remember { mutableStateOf(false) }
    if (atFair) {
        com.macksie.app.ui.fair.FairScreen(
            fairRepository = app.fairRepository,
            myName = accountName,
            onBack = { atFair = false },
            computeRepository = app.computeRepository,
            loadAudioChoices = { app.computeAudioChoices() },
        )
        return
    }
    // THE WALL stands beside the rooms (Kit Wall W1): space
    // 31's own door (the canon re-key). A shelf's TAKE
    // deep-links here with its kit standing first (wallFocus).
    // Kids never reach it: space 17 is ABSENT in family mode,
    // and no kid path opens this state.
    var atWall by remember { mutableStateOf(false) }
    var wallFocus by remember { mutableStateOf<String?>(null) }
    if (atWall) {
        com.macksie.app.ui.wall.WallScreen(
            wallRepository = app.wallRepository,
            onBack = { atWall = false },
            focusKit = wallFocus,
        )
        return
    }
    // THE ROOMS stand beside the rooms (space 10): the
    // chatrooms — open rooms, standing in them under a worn
    // name, the kept stretch, the pin. Kids never reach it:
    // space 10 is ABSENT in family mode, its door below is
    // guarded by RoomsDoor besides, and every road refuses a
    // family account in the Core's own sentence.
    var atRooms by remember { mutableStateOf(false) }
    if (atRooms) {
        com.macksie.app.ui.rooms.RoomsScreen(
            roomsRepository = app.roomsRepository,
            boardsRepository = app.boardsRepository,
            memberName = accountName,
            onBack = { atRooms = false },
        )
        return
    }
    // TEDDY QUEST stands beside the rooms (TEDDY-QUEST.md
    // §6): KNOW's field shelf (space 4), reached by its door
    // in the KNOW panel below. The door stands for grown-ups
    // AND kids alike — space 4 is PRESENT in the family
    // version and BoardsPanel renders there unchanged — so
    // it is never gated !isKid: this room is the kids' own
    // game, and the Core has no family refusal here.
    var atTeddy by remember { mutableStateOf(false) }
    if (atTeddy) {
        com.macksie.app.ui.teddy.TeddyScreen(
            teddyRepository = app.teddyRepository,
            libraryRepository = app.libraryRepository,
            myName = accountName,
            onBack = { atTeddy = false },
        )
        return
    }
    // THE KINGDOM KART BOARD stands beside the rooms (Kit
    // Wall W1): space 3's second door, under the arcade —
    // reached only while the kart kit is installed and never
    // in family mode (the panel guards !vm.isKid).
    var atKart by remember { mutableStateOf(false) }
    if (atKart) {
        com.macksie.app.ui.play.KartBoardScreen(
            wallRepository = app.wallRepository,
            onBack = { atKart = false },
        )
        return
    }
    var atCommons by remember { mutableStateOf(false) }
    if (atCommons) {
        com.macksie.app.ui.places.CommonsScreen(
            placesRepository = app.placesRepository,
            directoryRepository = app.directoryRepository,
            myName = accountName,
            onOpenHearthstone = {
                atCommons = false
                atHearthstone = true
            },
            onBack = { atCommons = false },
        )
        return
    }
    var atWork by remember { mutableStateOf<com.macksie.app.ui.work.WorkFace?>(null) }
    val workStart = atWork
    if (workStart != null) {
        com.macksie.app.ui.work.WorkScreen(
            workRepository = app.workRepository,
            myName = accountName,
            startFace = workStart,
            onBack = { atWork = null },
            housesRepository = app.housesRepository,
            commentsRepository = app.threadCommentsRepository,
        )
        return
    }
    // THE HOUSES stand beside the rooms (item (h), slice W3),
    // in the Workbench neighborhood with MY WORK and THE
    // PAPERS: a house is a named thing the member holds — its
    // people, its board section, its papers drawer, its
    // Ledger face, and its morning room. Family accounts
    // have no houses at all — the door below is hidden by
    // the same /me family read that hides the work doors,
    // and the Core's family sentence is the backstop.
    var atHouses by remember { mutableStateOf(false) }
    if (atHouses) {
        com.macksie.app.ui.houses.HousesScreen(
            housesRepository = app.housesRepository,
            workRepository = app.workRepository,
            papersRepository = app.papersRepository,
            ledgerRepository = app.ledgerRepository,
            meetingsRepository = app.meetingsRepository,
            myName = accountName,
            onBack = { atHouses = false },
        )
        return
    }
    // THE LEDGER stands beside the rooms (item (h), slice
    // W3): space 19's money face — the four piles, the
    // raising of an invoice, the two marks, and my shop
    // standing beside them. No money moves in the app, and
    // no Standing number stands here. Family accounts have
    // no Ledger at all — the door below is hidden by the
    // same /me family read, and the Core's family sentence
    // is the backstop.
    var atLedger by remember { mutableStateOf(false) }
    if (atLedger) {
        com.macksie.app.ui.ledger.LedgerScreen(
            ledgerRepository = app.ledgerRepository,
            housesRepository = app.housesRepository,
            workRepository = app.workRepository,
            myName = accountName,
            onBack = { atLedger = false },
        )
        return
    }
    // THE PAPERS stand beside the rooms (item (h), slice W2),
    // in the Workbench neighborhood with MY WORK: the member's
    // private papers and their signed agreements. Family
    // accounts have no Papers at all — the door below is hidden
    // by the same /me family read that hides the work doors,
    // and the Core's family sentence is the backstop.
    var atPapers by remember { mutableStateOf(false) }
    if (atPapers) {
        com.macksie.app.ui.papers.PapersScreen(
            papersRepository = app.papersRepository,
            myName = accountName,
            onBack = { atPapers = false },
        )
        return
    }
    var workFamily by remember { mutableStateOf<Boolean?>(null) }
    LaunchedEffect(Unit) {
        workFamily = runCatching { app.meetingsRepository.meIsFamily() }.getOrNull()
    }

    // ALL APPS stands beside the rooms: space 30's shelf of the
    // phone's own apps (Launcher Slice B). Being the phone's home
    // is a fact of the device, not of the member's key — the same
    // drawer opens from the stranger's porch.
    var atApps by remember { mutableStateOf(false) }
    if (atApps) {
        com.macksie.app.ui.launcher.AppDrawerScreen(
            onBack = { atApps = false },
            onPinApp = { app, space -> vm.pinApp(space, app.packageName) },
            memberPins = vm.pinsMap,
        )
        return
    }

    // Pinning (launcher Slice C): the app picker for the space
    // lifted in tend mode — choose the phone app that will veil
    // the space until it is struck.
    var pinningSpace by remember { mutableStateOf<Int?>(null) }
    val pinning = pinningSpace
    if (pinning != null) {
        val pickerContext = LocalContext.current
        var pickerApps by remember(pinning) {
            mutableStateOf<List<com.macksie.app.launcher.InstalledApp>?>(null)
        }
        LaunchedEffect(pinning) {
            pickerApps = kotlinx.coroutines.withContext(kotlinx.coroutines.Dispatchers.IO) {
                com.macksie.app.launcher.LauncherApps.loadApps(pickerContext)
            }
        }
        com.macksie.app.ui.launcher.PinAppPicker(
            apps = pickerApps,
            onPick = { app ->
                vm.pinApp(pinning, app.packageName)
                vm.tendDone()
                pinningSpace = null
            },
            onBack = { pinningSpace = null },
        )
        return
    }

    // The public reading rooms stand beside the wake: the same
    // rooms a stranger reads from the porch (APP-OPEN-WORLD.md),
    // hosted here from their own spaces on the member's grid.
    var atRoom by remember { mutableStateOf<PublicRoom?>(null) }
    if (atRoom != null) {
        val trollKey by app.trollRepository.key.collectAsState()
        PublicRoomScreen(
            room = atRoom!!,
            repository = app.entranceRepository,
            onBack = { atRoom = null },
            trollRepository = app.trollRepository,
            trollKeyName = trollKey?.name,
            podcastRepository = app.podcastRepository,
            heraldRepository = app.heraldRepository,
            playerHost = app.playerHost,
            iptvRepository = app.iptvRepository,
            iptvStore = app.iptvStore,
            memberRepository = app.memberRepository,
            memberSignedIn = true,
            recordingsStore = app.recordingsStore,
            splitRepository = app.splitRepository,
            bankRepository = app.bankRepository,
            wallInstalled = installedKits,
            onTakeChannels = {
                atRoom = null
                wallFocus = "channels"
                atWall = true
            },
        )
        return
    }

    // Launcher mode (Slice B): a HOME press on the standing home
    // app raises the pulse — fold every open room back to the
    // butterfly, so HOME lands on the grid itself.
    val homePulse by app.homePulse.collectAsState()
    LaunchedEffect(homePulse) {
        if (homePulse > 0) {
            atTable = false
            atInvite = false
            atBeacon = false
            atPlay = false
            atWake = false
            atLocation = false
            atApps = false
            atMeet = false
            atField = false
            atShops = false
            atFair = false
            atWall = false
            atTeddy = false
            atKart = false
            atWork = null
            atPapers = false
            atRoom = null
        }
    }

    // The beacon's ears open with the home screen: it listens while
    // the app is open, and sleeps when it closes.
    LaunchedEffect(accountName) {
        if (accountName.isNotBlank()) app.beaconRuntime.start(accountName)
    }

    // The Sentry heals with the home screen: if the Core says
    // this member's sharing stands on (it was on when the app
    // last closed, or the service died), the service is raised
    // again; if the Core says off, nothing here moves. The
    // Core's word is the standing; this only carries it out.
    LaunchedEffect(accountName) {
        if (accountName.isNotBlank()) {
            runCatching { app.locationController.refreshStanding() }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.SpaceBetween,
        ) {
            Text("Macksie", style = MaterialTheme.typography.titleMedium, color = GoldPale)
            Text(accountName, style = MaterialTheme.typography.titleMedium, color = VioletPale)
        }
        Spacer(Modifier.height(12.dp))
        // Via Lactea: the grid's heading, in the same spirit as
        // the desktop home — the fancy name as the title over the
        // grid, the plain sentence kept below it (founder wording
        // order 2026-12-01; desktop f9765c4).
        Text(
            ButterflyHomeWords.GRID_HEADING,
            style = MaterialTheme.typography.headlineMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(16.dp))

        // Du's lesson (ONE-BUTTERFLY section 6): at the first entry
        // she pulses 1, 17, 33 in turn — look, making, the centre —
        // and any first touch ends it. Space 22 replays it.
        val context = androidx.compose.ui.platform.LocalContext.current
        val prefs = remember {
            context.getSharedPreferences("macksie-butterfly", android.content.Context.MODE_PRIVATE)
        }

        // Launcher mode (Slice B): ask for the Home role ONCE,
        // after first entry — the system's own asking, which the
        // member may always refuse; answered either way, it is
        // never asked again. Choosing is the user's act, in the
        // system's house; the drawer's foot keeps a deliberate
        // ask for anyone who goes looking later.
        val homeRoleAsk = rememberLauncherForActivityResult(
            ActivityResultContracts.StartActivityForResult(),
        ) { }
        LaunchedEffect(accountName) {
            if (accountName.isNotBlank()) {
                // The gate is the law in pure form (HomeRoleGate):
                // claim the one ask first, so a decline - or any
                // answer - is persisted and never asked again.
                val gate = com.macksie.app.launcher.HomeRoleGate(
                    object : com.macksie.app.launcher.AskedStore {
                        override fun read(): Boolean =
                            prefs.getBoolean(com.macksie.app.launcher.HomeRoleAsk.PREF_KEY, false)
                        override fun write(value: Boolean) {
                            prefs.edit()
                                .putBoolean(com.macksie.app.launcher.HomeRoleAsk.PREF_KEY, value)
                                .apply()
                        }
                    },
                )
                if (gate.claim(com.macksie.app.launcher.LauncherApps.isDefaultHome(context))) {
                    runCatching {
                        homeRoleAsk.launch(
                            com.macksie.app.launcher.LauncherApps.homeRoleRequestIntent(context),
                        )
                    }
                }
            }
        }

        var lessonBeat by remember { mutableStateOf(-1) }
        LaunchedEffect(accountName) {
            if (accountName.isNotBlank() && !prefs.getBoolean("du-lesson-seen", false)) {
                lessonBeat = 0
            }
        }
        // The lesson pulses the Forge (17) — an absent room in
        // the family version. A kid's first entry skips the
        // lesson rather than point at a wall.
        LaunchedEffect(vm.familyStanding) {
            if (vm.isKid && lessonBeat >= 0) {
                lessonBeat = -1
                prefs.edit().putBoolean("du-lesson-seen", true).apply()
            }
        }
        LaunchedEffect(lessonBeat) {
            when (lessonBeat) {
                0 -> {
                    vm.select(1)
                    kotlinx.coroutines.delay(1700)
                    if (lessonBeat == 0) lessonBeat = 1
                }
                1 -> {
                    vm.select(17)
                    kotlinx.coroutines.delay(1700)
                    if (lessonBeat == 1) lessonBeat = 2
                }
                2 -> {
                    vm.select(ButterflyLayout.CENTRE)
                    kotlinx.coroutines.delay(1700)
                    if (lessonBeat == 2) {
                        lessonBeat = -1
                        prefs.edit().putBoolean("du-lesson-seen", true).apply()
                    }
                }
            }
        }
        if (lessonBeat >= 0) {
            Text(
                "\u273F",
                style = MaterialTheme.typography.headlineMedium,
                color = GoldBright,
            )
            Spacer(Modifier.height(4.dp))
        }

        // One tap, two faces: the grid and the list open a
        // space by the very same hand.
        val tapCell: (Int) -> Unit = { cell ->
            when {
                lessonBeat >= 0 -> {
                    lessonBeat = -1
                    prefs.edit().putBoolean("du-lesson-seen", true).apply()
                    vm.select(cell)
                }
                vm.tending != null -> vm.tendTap(cell)
                vm.pinsMap.containsKey(cell) -> {
                    // A veiled space (launcher Slice C): the
                    // tap belongs to the pinned app.
                    val pkg = vm.pinsMap.getValue(cell)
                    runCatching {
                        context.packageManager.getLaunchIntentForPackage(pkg)
                            ?.addFlags(android.content.Intent.FLAG_ACTIVITY_NEW_TASK)
                            ?.let { context.startActivity(it) }
                    }
                }
                vm.isKid && FamilyMode.state(vm.moduleAt(cell)) == FamilyMode.State.ABSENT -> Unit
                else -> vm.select(cell)
            }
        }
        // The member's arrangement, drawn: quiet spaces sit
        // quieter on the grid, pinned spaces wear the accent.
        val resolved = vm.resolvedSpaces()
        val quietCells = resolved.filter { it.quiet }.map { it.n }.toSet()
        val pinnedCells = resolved.filter { it.pinned }.map { it.n }.toSet()
        val plainCellsOuter = if (vm.isKid) {
            (1..32).filter { cell ->
                FamilyMode.state(vm.moduleAt(cell)) == FamilyMode.State.ABSENT
            }.toSet()
        } else {
            emptySet()
        }
        // The list view (Modules Plan Part 2): the same 33
        // rooms in words, beside the butterfly, behind one
        // labelled switch.
        var listView by remember { mutableStateOf(false) }
        // The view switch (run #17): a segmented pair — the view
        // you are in wears the primary dress, the other wears the
        // secondary dress; both stay tappable, so the current view
        // never reads as disabled.
        Row {
            if (listView) {
                MacksieSecondaryButton(onClick = { listView = false }) {
                    Text(com.macksie.app.arrangement.ArrangementWords.VIEW_BUTTERFLY)
                }
            } else {
                MacksieButton(onClick = { listView = false }) {
                    Text(com.macksie.app.arrangement.ArrangementWords.VIEW_BUTTERFLY)
                }
            }
            Spacer(Modifier.width(12.dp))
            if (listView) {
                MacksieButton(onClick = { listView = true }) {
                    Text(com.macksie.app.arrangement.ArrangementWords.VIEW_LIST)
                }
            } else {
                MacksieSecondaryButton(onClick = { listView = true }) {
                    Text(com.macksie.app.arrangement.ArrangementWords.VIEW_LIST)
                }
            }
        }
        Spacer(Modifier.height(12.dp))

        Box(
            modifier = Modifier
                .fillMaxWidth()
                .weight(1f),
        ) {
            // The family version's wall: absent modules stand
            // as plain lattice, wherever the layout has put them.
            val plainCells = if (vm.isKid) {
                (1..32).filter { cell ->
                    FamilyMode.state(vm.moduleAt(cell)) == FamilyMode.State.ABSENT
                }.toSet()
            } else {
                emptySet()
            }
            if (listView) {
                ButterflyListColumn(
                    resolved = resolved,
                    plain = plainCellsOuter,
                    onTap = tapCell,
                    modifier = Modifier.fillMaxSize(),
                )
            } else {
            ButterflyGrid(
                selected = vm.selected,
                onSelect = tapCell,
                onLongSelect = { cell -> if (lessonBeat < 0) vm.tendArm(cell) },
                lit = vm.litSpaces,
                veiled = vm.pinsMap.keys,
                plain = plainCells,
                quiet = quietCells,
                pinnedCells = pinnedCells,
                modifier = Modifier.fillMaxSize(),
            )
            com.macksie.app.ui.launcher.PinOverlay(
                pins = vm.pinsMap,
                modifier = Modifier.fillMaxSize(),
            )
            }
        }
        // The pinned row, at thumb height (Modules Plan Wave
        // 1): the member's own pins, in butterfly order, each
        // chip opening its space by the same hand as the grid.
        val pinnedRow = com.macksie.app.arrangement.ArrangementResolve.pinnedRow(resolved)
            .filter { space -> !vm.isKid || space.n !in plainCellsOuter }
        if (pinnedRow.isNotEmpty()) {
            Spacer(Modifier.height(16.dp))
            Text(
                com.macksie.app.arrangement.ArrangementWords.PINNED_ROW_LABEL,
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(8.dp))
            Row(
                modifier = Modifier.horizontalScroll(rememberScrollState()),
                horizontalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                pinnedRow.forEach { space ->
                    MacksieButton(onClick = { tapCell(space.n) }) {
                        Text(
                            "${space.n} · ${space.name}" +
                                (space.kitName?.let { "— $it" } ?: ""),
                        )
                    }
                }
            }
        }
        Spacer(Modifier.height(24.dp))

        val cell = vm.selected
        if (cell == null) {
            Text(
                ButterflyHomeWords.GRID_SENTENCE,
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
        } else {
            val slot = if (vm.isKid) {
                // The presentation law, for a kid: the name stands,
                // and the note is one plain sentence.
                val module = vm.moduleAt(cell)
                ModuleSlot(
                    Modules.slotFor(module).name,
                    FamilyMode.PLAIN_NOTES[module] ?: Modules.slotFor(module).note,
                )
            } else {
                Modules.slotFor(vm.moduleAt(cell))
            }
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(slot.name, style = MaterialTheme.typography.titleLarge, color = GoldPale)
                Spacer(Modifier.height(4.dp))
                Text(slot.note, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
                if (cell in vm.litSpaces) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Woken first, by your placement.",
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
                val resolvedSpace = vm.resolvedAt(cell)
                var stackFlipped by remember(cell, resolvedSpace?.kitId) {
                    mutableStateOf(false)
                }
                if (resolvedSpace?.kitName != null) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "Hangs here: ${resolvedSpace.kitName}",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldBright,
                    )
                    Text(
                        com.macksie.app.arrangement.ArrangementWords.hungLine(
                            resolvedSpace.kitName,
                        ),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { stackFlipped = !stackFlipped }) {
                        Text(
                            if (stackFlipped) {
                                "Flip to the hung kit"
                            } else {
                                "Flip to the home room"
                            },
                        )
                    }
                }
                if (resolvedSpace?.quiet == true) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        com.macksie.app.arrangement.ArrangementWords.QUIET_LINE,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                if (resolvedSpace?.pinned == true) {
                    Spacer(Modifier.height(8.dp))
                    Text(
                        com.macksie.app.arrangement.ArrangementWords.PINNED_LINE,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                val kitStanding = resolvedSpace?.kitName != null && !stackFlipped
                val module = if (kitStanding) -1 else vm.moduleAt(cell)
                if (module == 1) {
                    Spacer(Modifier.height(16.dp))
                    TalkPanel(vm)
                }
                if (module == 2) {
                    Spacer(Modifier.height(16.dp))
                    MailPanel(vm)
                }
                if (module == 3) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atPlay = true }) { Text("Melee arcade") }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { atSaves = true }) { Text("Game saves") }
                    if (!vm.isKid) {
                        Spacer(Modifier.height(8.dp))
                        if ("kart" in installedKits) {
                            MacksieButton(onClick = { atKart = true }) { Text("Kingdom kart") }
                        } else {
                            com.macksie.app.ui.wall.WallShelfDoor(
                                roomName = "The kart",
                                shelfLine = com.macksie.app.wall.WallWords.shelfLine("Kart"),
                                onTake = { wallFocus = "kart"; atWall = true },
                            )
                        }
                    }
                }
                if (module == 4) {
                    Spacer(Modifier.height(16.dp))
                    BoardsPanel(vm, onTeddy = { atTeddy = true })
                }
                if (module == 5) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        com.macksie.app.ui.family.FamilyGiftsFace()
                    } else {
                        GiftsPanel(vm)
                        Spacer(Modifier.height(12.dp))
                        Text(
                            "The Hearthstone is the room of neighbours helping neighbours. " +
                                "Offers and asks stand on its board. Nothing is sold there.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(8.dp))
                        MacksieButton(onClick = { atHearthstone = true }) { Text("The hearthstone") }
                    }
                }
                if (module == 6) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atInvite = true }) { Text("INVITE") }
                }
                if (module == 8) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atRoom = PublicRoom.HERALD }) { Text("The Herald") }
                }
                if (module == 11) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        com.macksie.app.ui.family.FamilyShelfFace(
                            video = true,
                            onOpenLibrary = { atRoom = PublicRoom.LIBRARY },
                            onOpenPhotos = { atPhotos = true },
                        )
                    } else {
                        MacksieButton(onClick = { atRoom = PublicRoom.IVY }) { Text("The ivy") }
                    }
                }
                if (module == 20) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        com.macksie.app.ui.family.FamilyShelfFace(
                            video = false,
                            onOpenLibrary = { atRoom = PublicRoom.LIBRARY },
                            onOpenPhotos = { atPhotos = true },
                        )
                    } else {
                        MacksieButton(onClick = { atRoom = PublicRoom.HARP }) { Text("The Harp") }
                        Spacer(Modifier.height(8.dp))
                        MacksieButton(onClick = { atHarp = true }) { Text("Harp — your music & podcasts") }
                    }
                }
                if (module == 9) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atRoom = PublicRoom.LIBRARY }) { Text("\u00b6 THE LIBRARY") }
                }
                if (module == 10 && com.macksie.app.rooms.RoomsDoor.stands(vm.isKid)) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atRooms = true }) { Text("THE ROOMS") }
                }
                if (module == 12) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        // A kid's face of the Plaza's space is
                        // the Charter door — the one written
                        // stone. The Plaza's public face never
                        // stands for a kid (its guard below is
                        // the grown-up branch).
                        MacksieButton(onClick = { atRoom = PublicRoom.CHARTER }) { Text("\u2625 THE CHARTER") }
                    } else {
                        MacksieButton(onClick = { atRoom = PublicRoom.PLAZA }) { Text("\u2b21 THE PLAZA") }
                        Spacer(Modifier.height(12.dp))
                        // The Plaza's picture wall stands on
                        // the grown-up branch of space 12: the
                        // owner's published pictures, fed by
                        // the Core's wall roads. The kid branch
                        // above is the Charter door alone — this
                        // panel never stands for a kid.
                        com.macksie.app.ui.library.PlazaWallPanel(
                            libraryRepository = app.libraryRepository,
                            threadCommentsRepository = app.threadCommentsRepository,
                        )
                    }
                }
                if (module == 14) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atRoom = PublicRoom.COMMONS }) { Text("\u25c9 THE COMMONS") }
                }
                if (module == 15) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atShops = true }) { Text("The Shops") }
                }
                if (module == 16 && !vm.isKid) {
                    // MEETINGS at its canonical space (the
                    // re-key): it stood inside the Talk panel
                    // before; the room is the same, its home
                    // is space 16 now. Kids never stood here —
                    // the family Talk face carries no meetings,
                    // and space 16 is ABSENT besides.
                    Spacer(Modifier.height(16.dp))
                    com.macksie.app.ui.meetings.MeetingsSection(
                        repository = app.meetingsRepository,
                        myName = vm.memberName,
                    )
                }
                if (module == 17) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atRoom = PublicRoom.FORGE }) { Text("⚒ The forge") }
                }
                if (module == 13) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        com.macksie.app.ui.family.FamilyTableFace()
                    } else {
                        MacksieButton(onClick = { atTable = true }) { Text("THE TABLE") }
                        Spacer(Modifier.height(8.dp))
                        MacksieButton(onClick = { atRoom = PublicRoom.CHARTER }) { Text("\u2625 THE CHARTER") }
                        Spacer(Modifier.height(8.dp))
                        MacksieButton(onClick = { atRoom = PublicRoom.BRIDGE }) { Text("\u2229 THE BRIDGE") }
                    }
                }
                if (module == 21 && !vm.isKid) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atFair = true }) { Text("THE FAIR") }
                }
                if (module == 22) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { lessonBeat = 0 }) { Text("\u273F DÙ") }
                }
                if (module == 25) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atBeacon = true }) { Text("THE BEACON") }
                }
                if (module == 26) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atWake = true }) { Text("THE WAKE") }
                }
                if (module == 30) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atLantern = true }) { Text("Lantern — the built-in browser") }
                }
                if (module == 27) {
                    Spacer(Modifier.height(16.dp))
                    if (!vm.isKid && "sentry" !in installedKits) {
                        com.macksie.app.ui.wall.WallShelfDoor(
                            roomName = "THE SENTRY",
                            shelfLine = com.macksie.app.wall.WallWords.shelfLine("Sentry"),
                            onTake = { wallFocus = "sentry"; atWall = true },
                        )
                    } else {
                        MacksieButton(onClick = { atLocation = true }) { Text("The sentry") }
                    }
                }
                if (module == 28) {
                    Spacer(Modifier.height(16.dp))
                    if (!vm.isKid && "road" !in installedKits) {
                        com.macksie.app.ui.wall.WallShelfDoor(
                            roomName = "THE ROAD",
                            shelfLine = com.macksie.app.wall.WallWords.shelfLine("Road"),
                            onTake = { wallFocus = "road"; atWall = true },
                        )
                    } else {
                        MacksieButton(onClick = { atRoad = true }) { Text("\u27a4") }
                    }
                }
                if (module == 29) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atMeet = true }) { Text("♡ Meet") }
                }
                if (module == 23) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atField = true }) { Text("The field") }
                }
                if (module == 30) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atApps = true }) { Text("▩ All apps") }
                }
                if (module == 31) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { wallFocus = null; atWall = true }) { Text("THE WALL") }
                }
                if (module == 14 && workFamily != true && !vm.isKid) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atWork = com.macksie.app.ui.work.WorkFace.BOARD }) { Text("The work board") }
                    Spacer(Modifier.height(8.dp))
                    Text(
                        "The Commons is every place in the world. Walk the places, read their boards, and make one your home.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { atCommons = true }) { Text("THE COMMONS") }
                }
                if (module == 18 && workFamily != true && !vm.isKid) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atWork = com.macksie.app.ui.work.WorkFace.MINE }) { Text("My work") }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { atPapers = true }) { Text("The papers") }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { atHouses = true }) { Text("Houses") }
                }
                if (module == 19 && vm.isKid) {
                    Spacer(Modifier.height(16.dp))
                    com.macksie.app.ui.family.FamilyBookFace()
                }
                if (module == 19 && workFamily != true && !vm.isKid) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atLedger = true }) { Text("THE LEDGER") }
                }
                if (module == 7) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atPhotos = true }) { Text("◫ Photos") }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = { atMusic = true }) { Text("♪ Music") }
                }
                if (module == 32) {
                    Spacer(Modifier.height(16.dp))
                    MacksieButton(onClick = { atFiles = true }) { Text("▦ Files") }
                }
                if (module == ButterflyLayout.CENTRE) {
                    Spacer(Modifier.height(16.dp))
                    if (vm.isKid) {
                        com.macksie.app.ui.family.FamilyCentreFace(
                            accountName = accountName,
                            giftsSentence = vm.placementNote?.sentence,
                            onLists = { atLists = true },
                            onNotifications = { atNotifications = true },
                            notificationsUnread = notificationsUnread,
                        )
                    } else {
                        CentrePanel(
                            vm,
                            accountName,
                            fairRepository = app.fairRepository,
                            onDevices = { atDevices = true },
                            onFamily = { atFamily = true },
                            onLists = { atLists = true },
                            onContacts = { atContacts = true },
                            onNotifications = { atNotifications = true },
                            notificationsUnread = notificationsUnread,
                            phoneRepository = app.phoneRepository,
                        )
                    }
                }
            }
        }
        // The old button stack (TABLE / INVITE / BEACON / WAKE as
        // full-width buttons below the grid) is gone: each door now
        // opens from its own space on the butterfly (ONE-BUTTERFLY).
        if (vm.tending != null) {
            Spacer(Modifier.height(16.dp))
            Text(
                "Tending: touch another space to swap, or touch this one again to set it down.",
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
        }
        // Pinning is tending too (launcher Slice C): the lifted
        // space may take a phone app as its face, or give one back.
        val tendingSpace = vm.tending
        if (tendingSpace != null) {
            Spacer(Modifier.height(8.dp))
            val pinnedPkg = vm.pinsMap[tendingSpace]
            if (pinnedPkg != null) {
                val pinnedLabel = runCatching {
                    val info = context.packageManager.getApplicationInfo(pinnedPkg, 0)
                    context.packageManager.getApplicationLabel(info).toString()
                }.getOrDefault(pinnedPkg)
                Row(verticalAlignment = androidx.compose.ui.Alignment.CenterVertically) {
                    Text(
                        "$pinnedLabel stands pinned here.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.width(12.dp))
                    MacksieButton(onClick = {
                        vm.unpinApp(tendingSpace)
                        vm.tendDone()
                    }) { Text("Unpin") }
                }
            } else {
                MacksieButton(onClick = { pinningSpace = tendingSpace }) { Text("PIN an app here") }
            }
        }
    }
}

/**
 * The GIFTS space: the member's three answers, as first given —
 * they live on the boards the answers founded, so the gifts are
 * read there. Only the member's own boards stand here.
 */
@Composable
private fun GiftsPanel(vm: ButterflyHomeViewModel) {
    LaunchedEffect(Unit) { vm.loadBoards() }
    val mine = vm.boardList?.filter { it.invitee == vm.memberName }
    Column(modifier = Modifier.fillMaxWidth()) {
        when {
            mine == null -> Text(
                "Your gifts are being read\u2026",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            mine.isEmpty() -> Text(
                "No gifts stand yet. Your answers at the door found these boards.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> mine.forEachIndexed { index, board ->
                Column(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { vm.openBoard(board.topicId) }
                        .padding(vertical = 6.dp),
                ) {
                    Text(board.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Your answer founded this board.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                if (index < mine.lastIndex) Hairline()
            }
        }
    }
}

/**
 * THE CENTRE: identity itself — the member's name, their placement
 * sentence, the road they carried in on, and the backup jewel: who
 * holds their copy, whom they hold for, and the last run's word.
 */
@Composable
private fun CentrePanel(
    vm: ButterflyHomeViewModel,
    accountName: String,
    fairRepository: com.macksie.app.fair.FairRepository? = null,
    onDevices: () -> Unit = {},
    onFamily: () -> Unit = {},
    onLists: () -> Unit = {},
    onContacts: () -> Unit = {},
    onNotifications: () -> Unit = {},
    notificationsUnread: Int = 0,
    phoneRepository: com.macksie.app.phone.PhoneRepository? = null,
) {
    val facts = vm.facts
    Column(modifier = Modifier.fillMaxWidth()) {
        Text(accountName, style = MaterialTheme.typography.titleMedium, color = GoldBright)
        // LOG IN ONCE + MY FAMILY (item (g)): the centre's two
        // household faces — the devices that speak for the member,
        // and the children linked to them.
        Spacer(Modifier.height(12.dp))
        Row {
            GardenPrimaryButton(onClick = onDevices) { Text("My devices") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = onFamily) { Text("My family") }
        }
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = onLists) { Text("MY LISTS") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = onContacts) { Text("My contacts") }
        }
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = onNotifications) {
                Text(com.macksie.app.notifications.NotificationsWords.doorLabel(notificationsUnread))
            }
        if (phoneRepository != null) {
            Spacer(Modifier.height(16.dp))
            Hairline()
            Spacer(Modifier.height(16.dp))
            com.macksie.app.ui.phone.PhoneSettingsSection(phoneRepository)
        }
        }
        Spacer(Modifier.height(8.dp))
        Text(
            com.macksie.app.arrangement.ArrangementWords.arrangementNote(
                vm.arrangementDeviceView?.copyStands == true,
            ),
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        vm.placementNote?.let { placement ->
            Spacer(Modifier.height(8.dp))
            Text(placement.sentence, style = MaterialTheme.typography.bodyMedium, color = GoldPale)
        }
        if (facts == null) {
            Spacer(Modifier.height(8.dp))
            Text(
                "The centre is being read\u2026",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        } else {
            facts.carriedMask?.let { mask ->
                Spacer(Modifier.height(8.dp))
                Text(
                    "You came by the troll road, as $mask, and the Table let you in.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(12.dp))
            val jewel = facts.jewel
            Text(
                "Your copy is held by ${jewel.heldBy ?: "no one yet"}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Text(
                "You hold for ${jewel.holdsFor ?: "no one yet"}.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Text(
                when (jewel.lastRunComplete) {
                    true -> "The last run finished whole (${jewel.lastRunFiles ?: 0} files)."
                    false -> "The last run did not finish whole."
                    null -> "No run has landed yet."
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            // AUTOMATIC BACKUPS (run 9): the sweep runs the
            // member's backup on its own, once a day; the centre
            // says when it last ran and when it runs next, in
            // plain words.
            Text(
                com.macksie.app.data.BackupWords.lastBackupLine(jewel),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Text(
                com.macksie.app.data.BackupWords.nextBackupLine(jewel),
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            // THE FAIR's centre line (design §4): the market
            // holding, read from contracts/mine and computed
            // on this phone — market-held for others, and the
            // names the member holds market copies with. A
            // stopped road leaves the line unspoken, never
            // invented.
            if (fairRepository != null) {
                var fairContracts by remember {
                    mutableStateOf<List<com.macksie.app.fair.FairContract>?>(null)
                }
                LaunchedEffect(accountName) {
                    fairContracts = runCatching { fairRepository.contractsMine() }.getOrNull()
                }
                fairContracts?.let { contracts ->
                    Spacer(Modifier.height(8.dp))
                    Text(
                        com.macksie.app.fair.FairWords.centreLine(contracts, accountName),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Text(
                        com.macksie.app.fair.FairWords.centreHeldForMeLine(contracts, accountName),
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
            }
            Spacer(Modifier.height(8.dp))
            Text(
                if (facts.invitesLeft == null) {
                    "Your giving has no number."
                } else {
                    "Invites given: ${facts.invitesUsed} \u00B7 left: ${facts.invitesLeft}"
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            // The Table's word on this member, shown plainly
            // (PULSE.md §5): a sentence a member cannot see is a
            // brand, not a season. A standing warning is named; a
            // standing demotion is named louder, with the knock —
            // the demoted member's own words opening the case
            // that judges the demotion itself.
            facts.warning?.let { warning ->
                Spacer(Modifier.height(12.dp))
                Text(
                    "The Table has warned you — case ${warning.caseId}" +
                        if (warning.atText.isNotBlank()) "· ${warning.atText}" else "",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
            }
            facts.demotion?.let { demotion ->
                Spacer(Modifier.height(12.dp))
                Text(
                    "THE MASK STANDS ON YOU since " +
                        demotion.atText.ifBlank { "the Table's verdict" } +
                        "— case ${demotion.caseId}, on the warning of case ${demotion.warningCaseId}." +
                        "You keep every feature; your public words are held until a seated Table member places them.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
                Spacer(Modifier.height(12.dp))
                var knockWords by remember { mutableStateOf("") }
                MacksieTextField(singleLine = false,
                    value = knockWords,
                    onValueChange = { knockWords = it.take(600) },
                    label = "Your words, knocking for restoration",
                    modifier = Modifier.fillMaxWidth(),
                )
                vm.knockNote?.let { spoken ->
                    Spacer(Modifier.height(8.dp))
                    Text(spoken, style = MaterialTheme.typography.bodySmall, color = GoldBright)
                }
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    enabled = !vm.knockBusy && knockWords.isNotBlank(),
                    onClick = { vm.knockForRestoration(knockWords) },
                ) { Text("Knock for restoration") }
            }
            if (facts.carriedMask == null) {
                // The post-entry claim door (Slice 4): a member who
                // came by the troll road but did not carry the note
                // in at activation can lay it here — once.
                Spacer(Modifier.height(16.dp))
                var claimText by remember { mutableStateOf("") }
                MacksieTextField(
                    value = claimText,
                    onValueChange = { claimText = it },
                    label = "Sealed note — if the Table granted your mask one",
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                vm.claimNote?.let { note ->
                    Spacer(Modifier.height(8.dp))
                    Text(note, style = MaterialTheme.typography.bodySmall, color = GoldBright)
                }
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    enabled = !vm.claimBusy && claimText.isNotBlank(),
                    onClick = { vm.layClaim(claimText.trim()) },
                ) { Text("Lay the claim") }
            }
        }
    }
}

/**
 * The KNOW space: the seed boards, the commons reading and
 * speaking space. Every board was founded at somebody's door —
 * the seed text and the answer are its first two posts, and
 * they are read here the way they were planted. Any member may
 * speak on a board: the composer stands under the posts (the
 * Commons board face's own idiom), a refusal is shown in the
 * Core's own sentence whole, and the reader's own held post
 * stands marked as held, as the Core sends it to its author.
 */
@Composable
private fun BoardsPanel(vm: ButterflyHomeViewModel, onTeddy: () -> Unit) {
    LaunchedEffect(Unit) { vm.loadBoards() }
    val detail = vm.openBoard
    Column(modifier = Modifier.fillMaxWidth()) {
        // TEDDY QUEST's door (TEDDY-QUEST.md §6): KNOW's
        // field shelf. BoardsPanel renders for a kid exactly
        // as for a grown-up (space 4 is PRESENT in the family
        // version), so this one door stands for both faces —
        // never gated !vm.isKid.
        MacksieButton(onClick = onTeddy) { Text("Teddy quest") }
        Spacer(Modifier.height(4.dp))
        Text(
            com.macksie.app.teddy.TeddyWords.DOOR_LINE,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(4.dp))
        Text(
            com.macksie.app.boards.BoardsWords.INTRO,
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))
        if (detail != null) {
            Text(detail.summary.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(4.dp))
            Text(
                "${detail.summary.inviter} planted · ${detail.summary.invitee} answered",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            if (detail.rules.isNotBlank()) {
                Spacer(Modifier.height(8.dp))
                Text(detail.rules, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            Spacer(Modifier.height(12.dp))
            var replyTo by remember(detail.summary.topicId) { mutableStateOf<com.macksie.app.boards.BoardPost?>(null) }
            detail.posts.forEachIndexed { index, post ->
                if (post.parentPostId != null) {
                    val parentAuthor = detail.posts.firstOrNull { it.postId == post.parentPostId }?.author
                    if (parentAuthor != null) {
                        Text(
                            com.macksie.app.boards.BoardsWords.replyLine(parentAuthor),
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(4.dp))
                    }
                }
                Text(post.author, style = MaterialTheme.typography.bodySmall, color = GoldPale)
                Spacer(Modifier.height(4.dp))
                Text(post.body, style = MaterialTheme.typography.bodyMedium, color = Starlight)
                if (post.held) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        com.macksie.app.boards.BoardsWords.HELD_LINE,
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
                if (post.placedBy != null) {
                    Spacer(Modifier.height(4.dp))
                    Text(
                        com.macksie.app.boards.BoardsWords.placedLine(post.placedBy),
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
                if (post.parentPostId == null) {
                    Spacer(Modifier.height(4.dp))
                    MacksieButton(onClick = { replyTo = post }) {
                        Text(com.macksie.app.boards.BoardsWords.REPLY_BUTTON)
                    }
                }
                if (index < detail.posts.lastIndex) {
                    Spacer(Modifier.height(12.dp))
                    Hairline()
                }
                Spacer(Modifier.height(12.dp))
            }
            vm.boardNote?.let {
                Text(it, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                Spacer(Modifier.height(8.dp))
            }
            var boardDraft by remember(detail.summary.topicId) { mutableStateOf("") }
            // The draft clears only when the re-read brings the
            // post home (Commons idiom: words are not lost to a
            // refusal — the Core's sentence stands above them).
            LaunchedEffect(detail) { boardDraft = ""; replyTo = null }
            if (replyTo != null) {
                Text(
                    com.macksie.app.boards.BoardsWords.replyingLine(replyTo!!.author),
                    style = MaterialTheme.typography.bodySmall,
                    color = GoldBright,
                )
                Spacer(Modifier.height(4.dp))
                MacksieButton(onClick = { replyTo = null }) {
                    Text(com.macksie.app.boards.BoardsWords.NOT_A_REPLY)
                }
                Spacer(Modifier.height(8.dp))
            }
            MacksieTextField(singleLine = false,
                value = boardDraft,
                onValueChange = { boardDraft = it },
                label = if (replyTo != null) {
                    com.macksie.app.boards.BoardsWords.REPLY_HINT
                } else {
                    com.macksie.app.boards.BoardsWords.POST_HINT
                },
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(8.dp))
            MacksieButton(
                onClick = {
                    val text = boardDraft.trim()
                    if (text.isEmpty() || vm.boardBusy) return@MacksieButton
                    vm.postToBoard(text, replyTo?.postId)
                },
            ) { Text("Post") }
            Spacer(Modifier.height(8.dp))
            MacksieButton(onClick = { vm.closeBoard() }) { Text("The boards") }
        } else {
            val list = vm.boardList
            when {
                list == null -> Text(
                    "The boards are being read…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                list.isEmpty() -> Text(
                    com.macksie.app.boards.BoardsWords.LIST_EMPTY,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                else -> list.forEachIndexed { index, board ->
                    Column(
                        modifier = Modifier
                            .fillMaxWidth()
                            .clickable { vm.openBoard(board.topicId) }
                            .padding(vertical = 6.dp),
                    ) {
                        Text(board.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                        Spacer(Modifier.height(4.dp))
                        Text(
                            "${board.inviter} planted · ${board.invitee} answered",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                    }
                    if (index < list.lastIndex) Hairline()
                }
            }
        }
    }
}

/**
 * The Talk space: a working thread against the encrypted on-device
 * store, kept honest against the home Core by [com.macksie.app.talk.HttpMessagesRepository] —
 * sends ride the door home, and a poll brings the other member's
 * words down. A send that cannot reach home waits here as QUEUED.
 * Words rest in glass bubbles on the field: yours edged in gold,
 * theirs in pale violet. Voice notes ride the same road: spoken
 * here, carried home, and heard from the phone once fetched.
 */
@Composable
private fun TalkPanel(vm: ButterflyHomeViewModel) {
    val thread by vm.thread.collectAsState()
    val contact = if (vm.isKid) vm.talkContact else vm.counterpart
    var draft by remember { mutableStateOf("") }
    // The fuse for the next message (EXPANSION.md §1): chosen
    // before sending, in plain words, and reset to "stays"
    // after each send. The family version has no such state in
    // use — its composer below shows no fuse picker at all.
    var vanishChoice by remember { mutableStateOf<Long?>(null) }
    val context = LocalContext.current

    // The voice-note machinery: one recorder, one file in flight,
    // and the microphone's leave — asked for only when the member
    // reaches for it, never before.
    val recorder = remember { VoiceRecorder() }
    var recording by remember { mutableStateOf(false) }
    var recordFile by remember { mutableStateOf<File?>(null) }
    var recordSeconds by remember { mutableStateOf(0) }
    var earClosed by remember { mutableStateOf(false) }
    var capNote by remember { mutableStateOf<String?>(null) }

    fun beginRecording() {
        val file = File(
            File(context.filesDir, "talk-media"),
            "outgoing-${System.currentTimeMillis()}.${VoiceRecorder.EXTENSION}",
        )
        runCatching { recorder.start(file) }.onSuccess {
            recordFile = file
            recording = true
            earClosed = false
            capNote = null
        }
    }

    val micPermission = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) beginRecording() else earClosed = true
    }

    fun reachForTheMicrophone() {
        val granted = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.RECORD_AUDIO,
        ) == PackageManager.PERMISSION_GRANTED
        if (granted) {
            beginRecording()
        } else {
            micPermission.launch(Manifest.permission.RECORD_AUDIO)
        }
    }

    fun stopAndSend() {
        val file = recordFile ?: return
        recording = false
        recordFile = null
        if (recorder.stop()) vm.sendVoice(file) else file.delete()
    }

    fun discardRecording() {
        recording = false
        recorder.stop()
        recordFile?.delete()
        recordFile = null
    }

    LaunchedEffect(recording) {
        if (recording) {
            recordSeconds = 0
            while (true) {
                delay(1_000)
                recordSeconds += 1
                // The cap (item (c) §1a): at the longest note the
                // Core's 3 MiB can hold, the recording stops and
                // the note still sends, with the panel saying so.
                if (recordSeconds >= VoiceRecorder.MAX_SECONDS) {
                    capNote =
                        "That is the longest note home can carry (${VoiceRecorder.MAX_SECONDS} seconds). It sends as it stands."
                    stopAndSend()
                    break
                }
            }
        }
    }
    DisposableEffect(Unit) {
        onDispose { recorder.release() }
    }
    LaunchedEffect(Unit) { vm.ensureCounterpart() }
    // The ceremony's authority: how the pair's proposal stands is
    // read from GET /bond whenever the thread is opened.
    LaunchedEffect(Unit) { vm.loadBond() }

    // The flag's working memory: which message is being confirmed,
    // and the Table's spoken answer where a flag was raised.
    val removedIds by vm.removedMessageIds.collectAsState()
    var confirmingFlagId by remember { mutableStateOf<Long?>(null) }
    val flagNotes = remember { mutableStateMapOf<Long, String>() }

    val callApp = context.applicationContext as com.macksie.app.MacksieApp
    val callVm: com.macksie.app.calls.CallViewModel = androidx.lifecycle.viewmodel.compose.viewModel(
        factory = androidx.lifecycle.viewmodel.viewModelFactory {
            initializer {
                com.macksie.app.calls.CallViewModel(callApp, callApp.callsRepository)
            }
        },
    )
    Column(modifier = Modifier.fillMaxWidth()) {
        if (vm.isKid) {
            // The family Talk face (§2 space 1): the kid's world
            // only — family and approved friends, picked by name.
            // No calls, no meetings, and no vanishing control:
            // none exists in the Core, and none is added here.
            Text(
                FamilyMode.TALK_INTRO,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
            val world = vm.kidWorld
            if (world == null) {
                Text(
                    "Your world is being read…",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            } else {
                val names = world.pickerNames(vm.memberName)
                if (names.isEmpty()) {
                    Text(
                        "No one stands in your world yet. Your grown-up can add friends for you.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    Row(
                        modifier = Modifier.horizontalScroll(rememberScrollState()),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        names.forEach { name ->
                            MacksieButton(onClick = { vm.selectTalkContact(name) }) {
                                Text(if (name == contact) "▸ $name" else name)
                            }
                        }
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
            Text(
                "To $contact",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        } else {
            CallControls(contact, callVm)
            Spacer(Modifier.height(12.dp))
            Text(
                "To ${contact} — through the door, home to home.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(12.dp))
        LazyColumn(
            modifier = Modifier
                .fillMaxWidth()
                .height(220.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            if (thread.isEmpty()) {
                item {
                    Text(
                        "Nothing yet. The first word is yours.",
                        color = VioletPale,
                        style = MaterialTheme.typography.bodyMedium,
                    )
                }
            }
            items(thread, key = { it.id }) { message ->
                val isVoice = message.mediaId != null || message.mediaLocalPath != null
                val remoteId = message.remoteId?.toLongOrNull()
                val isRemoved = remoteId != null && remoteId in removedIds
                Column(modifier = Modifier.fillMaxWidth()) {
                if (message.kind == "system") {
                    // A system line (item (c)): the house speaking
                    // in the thread — a quiet centred line, never
                    // a bubble, never flaggable.
                    Text(
                        message.body,
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                        modifier = Modifier
                            .align(Alignment.CenterHorizontally)
                            .padding(vertical = 4.dp),
                    )
                } else if (message.kind == "proposal") {
                    // THE CEREMONY (item (c) §7): the Ring, the
                    // stone, the letter — and, while the proposal
                    // stands and I am the partner, YES / NO. How
                    // it stands is read from GET /bond, the
                    // authority; the thread only renders it.
                    val record = message.proposalId?.let { vm.bondStanding?.proposalById(it) }
                    val standing = record?.state == "standing" ||
                        (record == null && vm.bondStanding?.standingProposal?.id == message.proposalId)
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = IndigoDeep.copy(alpha = 0.85f),
                        contentColor = Starlight,
                        border = BorderStroke(1.dp, GoldBright.copy(alpha = 0.5f)),
                        modifier = Modifier.align(Alignment.CenterHorizontally),
                    ) {
                        Column(
                            modifier = Modifier.padding(horizontal = 16.dp, vertical = 12.dp),
                            horizontalAlignment = Alignment.CenterHorizontally,
                        ) {
                            Text("❂", style = MaterialTheme.typography.headlineMedium, color = GoldBright)
                            Text(
                                "The stone: ${message.proposalStone ?: record?.stone ?: ""}",
                                style = MaterialTheme.typography.titleMedium,
                                color = GoldPale,
                            )
                            if (message.body.isNotBlank()) {
                                Spacer(Modifier.height(8.dp))
                                Text(message.body, style = MaterialTheme.typography.bodyMedium, color = Starlight)
                            }
                            val answered = record?.answeredWords()
                            when {
                                answered != null -> {
                                    Spacer(Modifier.height(8.dp))
                                    Text(answered, style = MaterialTheme.typography.titleSmall, color = GoldBright)
                                }
                                standing && !message.outgoing -> {
                                    Spacer(Modifier.height(8.dp))
                                    Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                        MacksieButton(onClick = { vm.answerProposal(true) }) { Text("Yes") }
                                        MacksieButton(onClick = { vm.answerProposal(false) }) { Text("No") }
                                    }
                                }
                                standing -> {
                                    Spacer(Modifier.height(8.dp))
                                    Text(
                                        "The ring stands. Waiting for their answer.",
                                        style = MaterialTheme.typography.bodySmall,
                                        color = VioletPale,
                                    )
                                }
                            }
                        }
                    }
                } else {
                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = if (message.outgoing) Arrangement.End else Arrangement.Start,
                ) {
                    if (isRemoved) {
                        Surface(
                            shape = RoundedCornerShape(16.dp),
                            color = IndigoDeep.copy(alpha = 0.5f),
                            contentColor = VioletPale,
                            border = BorderStroke(1.dp, VioletPale.copy(alpha = 0.25f)),
                        ) {
                            Text(
                                "Removed by the Table.",
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    } else {
                    Surface(
                        shape = RoundedCornerShape(16.dp),
                        color = if (message.outgoing) {
                            GlassVioletTop.copy(alpha = 0.85f)
                        } else {
                            IndigoDeep.copy(alpha = 0.85f)
                        },
                        contentColor = Starlight,
                        border = BorderStroke(
                            1.dp,
                            if (message.outgoing) {
                                GoldBright.copy(alpha = 0.35f)
                            } else {
                                VioletPale.copy(alpha = 0.18f)
                            },
                        ),
                    ) {
                        if (isVoice) {
                            VoiceNoteBubble(
                                fromLabel = if (message.outgoing) "You" else contact,
                                sizeBytes = message.mediaSizeBytes,
                                localPath = message.mediaLocalPath,
                                playerHost = callApp.playerHost,
                                onNeedMedia = { vm.ensureMedia(message) },
                            )
                        } else {
                            Text(
                                (if (message.outgoing) "You: " else "${contact}: ") + message.body,
                                style = MaterialTheme.typography.bodyMedium,
                                modifier = Modifier.padding(horizontal = 12.dp, vertical = 8.dp),
                            )
                        }
                    }
                    }
                }
                }
                // The fate of a vanishing message, in plain
                // words, under its bubble — for BOTH sides: the
                // fuse was the sender's choice, and its standing
                // is never a secret from the reader.
                if (!isRemoved) {
                    com.macksie.app.talk.VanishFuses.words(message.vanishAfterSeconds)?.let { fate ->
                        Text(
                            fate,
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                            modifier = Modifier.padding(start = 4.dp, top = 2.dp),
                        )
                    }
                }
                // The flag: the other member's words, while they
                // stand, may be brought before the Table. One tap
                // asks; the second speaks it to the Core. System
                // lines and the ceremony are never flagged.
                if (!message.outgoing && remoteId != null && !isRemoved &&
                    message.kind != "system" && message.kind != "proposal"
                ) {
                    val note = flagNotes[message.id]
                    when {
                        note != null -> Text(
                            note,
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldPale,
                            modifier = Modifier.padding(start = 4.dp, top = 2.dp),
                        )
                        confirmingFlagId == message.id -> Column(
                            modifier = Modifier.padding(start = 4.dp, top = 2.dp),
                        ) {
                            Text(
                                "The Table judges bad things.",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                                MacksieButton(onClick = {
                                    confirmingFlagId = null
                                    vm.flagMessage(remoteId) { spoken ->
                                        flagNotes[message.id] = spoken
                                    }
                                }) { Text("Bring") }
                                MacksieButton(onClick = { confirmingFlagId = null }) { Text("Let be") }
                            }
                        }
                        else -> Text(
                            if (vm.isKid) "This feels bad" else "Bring to the table",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                            modifier = Modifier
                                .clickable { confirmingFlagId = message.id }
                                .padding(start = 4.dp, top = 2.dp, end = 4.dp, bottom = 2.dp),
                        )
                    }
                }
                }
            }
        }
        vm.talkNote?.let { spoken ->
            Spacer(Modifier.height(8.dp))
            Text(spoken, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        if (!vm.isKid) {
            // The fuse picker (EXPANSION.md §1): how long the
            // next message stands, chosen before sending and
            // shown to both sides. The family version offers no
            // picker — vanishing is not part of it.
            Text(
                "How long this message stands:",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                for ((label, seconds) in com.macksie.app.talk.VanishFuses.CHOICES) {
                    val chosen = vanishChoice == seconds
                    Text(
                        if (chosen) "● $label" else label,
                        style = MaterialTheme.typography.bodyMedium,
                        color = if (chosen) GoldBright else VioletPale,
                        modifier = Modifier
                            .clickable { vanishChoice = seconds }
                            .padding(horizontal = 4.dp, vertical = 4.dp),
                    )
                }
            }
            Text(
                com.macksie.app.talk.VanishFuses.composerWords(vanishChoice),
                style = MaterialTheme.typography.bodySmall,
                color = GoldPale,
            )
            Spacer(Modifier.height(8.dp))
        }
        Row(modifier = Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieTextField(
                value = draft,
                onValueChange = { draft = it },
                label = "Word",
                singleLine = true,
                modifier = Modifier.weight(1f),
            )
            MacksieButton(onClick = {
                vm.send(draft, vanishChoice)
                draft = ""
                vanishChoice = null
            }) { Text("Send") }
        }
        Spacer(Modifier.height(8.dp))
        if (earClosed) {
            Text(
                "The ear is closed. Without leave to use the microphone, a voice note cannot be spoken.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        }
        capNote?.let { note ->
            Text(note, style = MaterialTheme.typography.bodySmall, color = GoldBright)
            Spacer(Modifier.height(8.dp))
        }
        if (recording) {
            Row(
                horizontalArrangement = Arrangement.spacedBy(8.dp),
                verticalAlignment = Alignment.CenterVertically,
            ) {
                Text(
                    "Speaking… ${recordSeconds}s",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                )
                MacksieButton(onClick = ::stopAndSend) { Text("Stop & send") }
                MacksieButton(onClick = ::discardRecording) { Text("Discard") }
            }
        } else {
            MacksieButton(onClick = ::reachForTheMicrophone) { Text("Voice") }
        }
    }
}

/** A letter's date, spoken shortly: "28 Nov 2026, 12:00". */
private fun mailDate(unix: Long): String =
    java.text.SimpleDateFormat("d MMM yyyy, HH:mm", java.util.Locale.UK)
        .format(java.util.Date(unix * 1000))

/**
 * The MAIL space: the member's letters, read through the home
 * Core. The list speaks sender, subject, and date, with unread
 * letters standing in brighter gold; a tap reads the letter whole
 * (and marks it seen at the server, as any reader does). Below the
 * list, the WRITE panel: a letter of the member's own, sent from
 * their own address. When the founder has not tied mail to the
 * member's name, the space says so plainly — no invented letters.
 * Attachments are named in v1, not opened.
 */
@Composable
private fun MailPanel(vm: ButterflyHomeViewModel) {
    LaunchedEffect(Unit) { vm.loadMail() }
    val letter = vm.openLetter
    Column(modifier = Modifier.fillMaxWidth()) {
        if (vm.isKid) {
            Text(
                FamilyMode.MAIL_INTRO,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        } else {
            Text(
                MailWords.INTRO,
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            Spacer(Modifier.height(8.dp))
        }
        if (letter != null) {
            Text(letter.subject.ifBlank { "(no subject)" }, style = MaterialTheme.typography.titleMedium, color = GoldBright)
            Spacer(Modifier.height(4.dp))
            Text(
                "From ${letter.from} · ${mailDate(letter.dateUnix)}",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
            if (letter.fromHtml) {
                Spacer(Modifier.height(4.dp))
                Text(
                    "This letter came dressed in finery; it is read here in plain words.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
            Spacer(Modifier.height(12.dp))
            Text(letter.text, style = MaterialTheme.typography.bodyMedium, color = Starlight)
            Spacer(Modifier.height(12.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MacksieButton(onClick = { vm.closeMailLetter() }) { Text("The letters") }
                MacksieButton(onClick = { vm.startReply(letter) }) { Text("Write back") }
            }
            return@Column
        }
        val inbox = vm.mailInbox
        when {
            inbox == null -> Text(
                "The letters are being fetched…",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            !inbox.mailSet -> Text(
                "No letters yet — the mail has not been tied to your name.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            else -> {
                inbox.address?.let { address ->
                    Text(
                        address,
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(8.dp))
                }
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { vm.loadMail("INBOX") }) {
                        Text(if (vm.mailFolder == "INBOX") "▸ Letters in" else "Letters in")
                    }
                    MacksieButton(onClick = { vm.loadMail("Sent") }) {
                        Text(if (vm.mailFolder == "Sent") "▸ Letters sent" else "Letters sent")
                    }
                }
                Spacer(Modifier.height(8.dp))
                if (inbox.letters.isEmpty()) {
                    Text(
                        if (vm.mailFolder == "Sent") {
                            "No letters you have sent stand here yet."
                        } else {
                            "Your box stands empty. No letters have landed yet."
                        },
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                } else {
                    inbox.letters.forEachIndexed { index, summary ->
                        Column(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { vm.openMailLetter(summary.uid) }
                                .padding(vertical = 6.dp),
                        ) {
                            Text(
                                summary.subject.ifBlank { "(no subject)" },
                                style = MaterialTheme.typography.titleMedium,
                                color = if (summary.seen) Starlight else GoldBright,
                            )
                            Spacer(Modifier.height(4.dp))
                            Text(
                                summary.from,
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Text(
                                mailDate(summary.dateUnix) +
                                    if (summary.hasAttachment) "· a parcel rides with it" else "",
                                style = MaterialTheme.typography.bodySmall,
                                color = VioletPale,
                            )
                            Text(
                                MailWire.readStateWords(summary.seen),
                                style = MaterialTheme.typography.bodySmall,
                                color = if (summary.seen) VioletPale else GoldBright,
                            )
                        }
                        if (index < inbox.letters.lastIndex) Hairline()
                    }
                }
                Spacer(Modifier.height(16.dp))
                Text("Write", style = MaterialTheme.typography.titleMedium, color = GoldPale)
                Spacer(Modifier.height(8.dp))
                var to by remember { mutableStateOf("") }
                var subject by remember { mutableStateOf("") }
                var body by remember { mutableStateOf("") }
                LaunchedEffect(vm.mailReplyNonce) {
                    if (vm.mailReplyNonce > 0) {
                        to = vm.mailReplyTo
                        subject = vm.mailReplySubject
                    }
                }
                if (vm.isKid) {
                    // The family Mail face (§2 space 2): the picker
                    // offers the kid's world only — a name becomes
                    // that member's kingdom address. Outside
                    // addresses are not offered.
                    val names = vm.kidWorld?.pickerNames(vm.memberName) ?: emptyList()
                    if (names.isEmpty()) {
                        Text(
                            "No one stands in your world yet. Your grown-up can add friends for you.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    } else {
                        Text(
                            "Write to:",
                            style = MaterialTheme.typography.bodySmall,
                            color = VioletPale,
                        )
                        Spacer(Modifier.height(8.dp))
                        Row(
                            modifier = Modifier.horizontalScroll(rememberScrollState()),
                            horizontalArrangement = Arrangement.spacedBy(8.dp),
                        ) {
                            names.forEach { name ->
                                MacksieButton(onClick = { to = "$name@macksie.com" }) {
                                    Text(if (to == "$name@macksie.com") "▸ $name" else name)
                                }
                            }
                        }
                    }
                } else {
                    MacksieTextField(
                        value = to,
                        onValueChange = { to = it },
                        label = "To",
                        singleLine = true,
                        modifier = Modifier.fillMaxWidth(),
                    )
                }
                Spacer(Modifier.height(8.dp))
                MacksieTextField(
                    value = subject,
                    onValueChange = { subject = it },
                    label = "Subject",
                    singleLine = true,
                    modifier = Modifier.fillMaxWidth(),
                )
                Spacer(Modifier.height(8.dp))
                MacksieTextField(singleLine = false,
                    value = body,
                    onValueChange = { body = it },
                    label = "The letter",
                    modifier = Modifier.fillMaxWidth(),
                    minLines = 4,
                )
                Spacer(Modifier.height(8.dp))
                MacksieButton(
                    onClick = {
                        vm.sendMail(to, subject, body) { sent ->
                            // The draft clears only when the letter
                            // is on the road; a refusal keeps it.
                            if (sent) {
                                body = ""
                                subject = ""
                                if (vm.mailFolder == "Sent") vm.loadMail()
                            }
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Send the letter") }
            }
        }
        vm.mailNote?.let { note ->
            Spacer(Modifier.height(8.dp))
            Text(note, style = MaterialTheme.typography.bodySmall, color = GoldPale)
        }
    }
}

/**
 * THE LIST VIEW (Modules Plan Part 2): the same 33 rooms in
 * words, beside the butterfly, for anyone who would rather
 * read than tap hexagons. The rows stand in canonical
 * order — the member's arrangement shows in words on each
 * row (a hung kit named, a quiet space marked quiet, a pin
 * marked pinned) — and every row opens its room by the very
 * same hand as the grid. In the family version the absent
 * spaces are wall here too: no row, no door to knock on.
 */
@Composable
private fun ButterflyListColumn(
    resolved: List<com.macksie.app.arrangement.ResolvedSpace>,
    plain: Set<Int>,
    onTap: (Int) -> Unit,
    modifier: Modifier = Modifier,
) {
    LazyColumn(modifier = modifier) {
        item {
            Text(
                com.macksie.app.arrangement.ArrangementWords.LIST_INTRO,
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
                modifier = Modifier.padding(vertical = 8.dp),
            )
        }
        items(resolved.filter { it.n !in plain }) { space ->
            Column(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { onTap(space.n) }
                    .padding(vertical = 10.dp),
            ) {
                Text(
                    "${space.n} · ${space.name}" +
                        (space.kitName?.let { "— hangs here: $it" } ?: ""),
                    style = MaterialTheme.typography.titleMedium,
                    color = if (space.pinned) GoldBright else GoldPale,
                )
                Text(
                    space.line,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                if (space.kitName != null) {
                    Text(
                        "A stack of two cards: the hung kit in front, the home room one flip behind.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                if (space.quiet) {
                    Text(
                        "Quiet on your butterfly — it still opens.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                }
                if (space.pinned) {
                    Text(
                        "Pinned — it stands in your pinned row.",
                        style = MaterialTheme.typography.bodySmall,
                        color = GoldBright,
                    )
                }
            }
        }
    }
}
