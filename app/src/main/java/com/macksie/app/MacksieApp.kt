package com.macksie.app

import android.app.Application
import com.macksie.app.auth.ApiClient
import com.macksie.app.beacon.BeaconKeysProvider
import com.macksie.app.beacon.BeaconRuntime
import com.macksie.app.auth.AuthRepository
import com.macksie.app.auth.HttpAuthRepository
import com.macksie.app.boards.BoardsRepository
import com.macksie.app.boards.HttpBoardsRepository
import com.macksie.app.joining.HttpJoiningRepository
import com.macksie.app.joining.JoiningRepository
import com.macksie.app.play.HttpPlayRepository
import com.macksie.app.play.PlayRepository
import com.macksie.app.mail.HttpMailRepository
import com.macksie.app.mail.MailRepository
import com.macksie.app.porch.EntranceRepository
import com.macksie.app.porch.HttpEntranceRepository
import com.macksie.app.troll.HttpTrollRepository
import com.macksie.app.troll.TrollKeyStore
import com.macksie.app.troll.TrollRepository
import com.macksie.app.auth.HttpRefreshTransport
import com.macksie.app.auth.SessionManager
import com.macksie.app.auth.SessionManagerImpl
import com.macksie.app.auth.TokenStore
import com.macksie.app.data.MessageRepository
import com.macksie.app.data.RoomMessageRepository
import com.macksie.app.data.db.DatabaseFactory
import com.macksie.app.data.db.MacksieDatabase
import com.macksie.app.seeds.HttpSeedsRepository
import com.macksie.app.seeds.SeedsRepository
import com.macksie.app.table.HttpTableRepository
import com.macksie.app.table.TableRepository
import com.macksie.app.talk.HttpMessagesRepository
import com.macksie.app.wake.WakeRuntime
import java.io.File

/**
 * Composition root. Hand-rolled on purpose: at two users a DI
 * framework is more machinery than the app. The auth layer is the
 * server-backed implementation ([HttpAuthRepository] +
 * [HttpRefreshTransport]) behind the same interfaces the fake
 * implemented; [FakeAuthRepository] remains in the tree for
 * offline UI work. Talk is the same shape one layer down:
 * [HttpMessagesRepository] carries the words to the home Core
 * while the Room store it wraps stays the record on the phone.
 * The base URL is a build config field
 * (default: the emulator's view of a dev Core on host loopback).
 */
class MacksieApp : Application() {

    lateinit var database: MacksieDatabase
        private set

    lateinit var sessionManager: SessionManager
        private set

    lateinit var authRepository: AuthRepository
        private set

    /** This phone's own troll: made on first open, no login, no
     *  network; kept (name + password) when the person chooses. */
    lateinit var localTroll: com.macksie.app.troll.LocalTroll
        private set

    /** A pass the phone was opened with (a `.macksie-pass` file or a
     *  `macksie://pass#` link), waiting to be offered. The root asks
     *  the person before it is used, and clears it. */
    val pendingPass = kotlinx.coroutines.flow.MutableStateFlow<com.macksie.app.auth.Pass?>(null)

    /** Said in plain words when an opened pass could not be read. */
    val passNotice = kotlinx.coroutines.flow.MutableStateFlow<String?>(null)

    lateinit var messageRepository: MessageRepository
        private set

    lateinit var seedsRepository: SeedsRepository
        private set

    lateinit var tableRepository: TableRepository
        private set

    lateinit var boardsRepository: BoardsRepository
        private set

    lateinit var joiningRepository: JoiningRepository
        private set

    lateinit var playRepository: PlayRepository
        private set

    lateinit var mailRepository: MailRepository
        private set

    /** The porch: the entrance's public rooms, read anonymously.
     *  A second, separate client — the entrance (the website's
     *  house) is not the Core (the members' house), and no path
     *  ever wanders across the two base URLs. */
    lateinit var entranceRepository: EntranceRepository
        private set

    /** The troll key: the entrance's lesser key, held natively.
     *  A third client beside the porch's anonymous one — same
     *  entrance base URL, but this one carries the mask's bearer
     *  token, kept in its own Keystore-wrapped store, apart from
     *  both the porch (which carries nothing) and the member
     *  session (a different house entirely). */
    lateinit var trollRepository: TrollRepository
        private set

    /** The Podcast Room's shelf (the Herald's space, 8): the
     *  reader's own list of feeds, kept in a file on this phone.
     *  Feeds are fetched one at a time through the entrance's
     *  gated road via the porch client; the shelf itself never
     *  leaves the phone. */
    lateinit var podcastRepository: com.macksie.app.podcast.PodcastRepository
        private set

    /** The Herald's news shelf (the Herald's space, 8): the
     *  reader's own list of news sources, kept in a file on this
     *  phone beside the Podcast Room's shelf. Feeds are fetched
     *  one at a time through the entrance's gated road via the
     *  porch client; the shelf itself never leaves the phone. */
    lateinit var heraldRepository: com.macksie.app.herald.HeraldRepository
        private set

    /** The house player (completion item (b)): one ExoPlayer for
     *  the whole app — stones, songs, episodes, and the member's
     *  own channels all play through it, with the dock at the
     *  butterfly's foot and the playback service behind it. */
    lateinit var playerHost: com.macksie.app.player.PlayerHost

    lateinit var ivyRepository: com.macksie.app.ivy.IvyRepository
        private set

    lateinit var threadCommentsRepository: com.macksie.app.comments.ThreadCommentsRepository
        private set

    /** Harp's road home (Run #4, Lane 2): music and podcasts
     *  against the member's own Core — search, saved shows,
     *  downloads, the shared playback state, and named playlists. */
    lateinit var harpRepository: com.macksie.app.harp.HarpRepository
        private set

    /** The Channels' road to the entrance's gate (iptv.js), and
     *  the member's Channels keeping (device file + their own
     *  Core's mirror). The codes themselves rest only in the
     *  keeping, never in this client's memory beyond a call. */
    lateinit var iptvRepository: com.macksie.app.iptv.IptvRepository
        private set
    lateinit var iptvStore: com.macksie.app.iptv.IptvStore
        private set

    /** The DVR's books: the recordings index + the schedules. */
    lateinit var recordingsStore: com.macksie.app.iptv.RecordingsStore
        private set

    /** The entrance's base address, for the hands that must mint
     *  a stream's token road themselves (the DVR). */
    fun entranceBaseUrl(): String = BuildConfig.MACKSIE_ENTRANCE_BASE_URL

    /** The widget host (launcher Slice D): created by
     *  MainActivity, which owns its listening lifecycle; the
     *  drawer's widget panel reads it from here. Null only before
     *  the activity first stands — the panel says so honestly if
     *  it is ever asked earlier. */
    var widgetHostManager: com.macksie.app.launcher.WidgetHostManager? = null

    lateinit var callsRepository: com.macksie.app.calls.CallsRepository
        private set

    /** The Meetings roads (slice M1): Talk rooms with a door —
     *  doors, threads, joins, hands, and host acts on the home
     *  Core; the media itself rides LiveKit (MeetingEngine). */
    lateinit var meetingsRepository: com.macksie.app.meetings.MeetingsRepository
        private set

    /** The Work Board's roads (item (h), slice W1): the board,
     *  the post, the take, the two-key close, the withdraw, and
     *  the Work Records — acts, never a score — on the home Core. */
    lateinit var workRepository: com.macksie.app.work.WorkRepository
        private set

    /** The Papers' roads (item (h), slice W2): my papers, the
     *  private paper's write / edit / grant / revoke, the
     *  agreement's making, the device-key sign, and the verify
     *  — on the home Core. The signer is this device's own
     *  activation key; the Papers mint no second key. */
    lateinit var papersRepository: com.macksie.app.papers.PapersRepository
        private set

    /** The Houses' roads (item (h), slice W3): my houses, the
     *  making of a house, its hands, and its morning room's
     *  door — on the home Core. The house's other furniture
     *  rides the work, papers, and ledger roads with the
     *  house's id. */
    lateinit var housesRepository: com.macksie.app.houses.HousesRepository
        private set

    /** The Ledger's roads (item (h), slice W3): my money
     *  face (and a house's), the raising of an invoice, and
     *  the paid / unpaid marks — on the home Core. No money
     *  moves on these roads; the paid mark says it went. */
    lateinit var ledgerRepository: com.macksie.app.ledger.LedgerRepository
        private set

    /** The bond roads (item (c)): ask / answer / end / propose on
     *  the home Core, and the Meet pass mint. */
    lateinit var bondRepository: com.macksie.app.bond.BondRepository
        private set

    /** The Field's roads (item (d)): waystones, the rendezvous,
     *  and the Bloom — the GPS game on the home Core. The Bloom
     *  secret is this phone's own, made once and kept in its
     *  preferences; it never leaves the phone except as the
     *  tokens it hashes into. */
    lateinit var gameRepository: com.macksie.app.game.GameRepository
        private set

    /** The Shops' roads (item (e)): the member's shops, orders,
     *  follows and Pulse on the home Core; the troll shops and
     *  the public river on the entrance, read anonymously on
     *  the porch's hand. */
    lateinit var shopRepository: com.macksie.app.shop.ShopRepository
    lateinit var libraryRepository: com.macksie.app.library.LibraryRepository
        private set

    lateinit var trollShopRepository: com.macksie.app.shop.TrollShopRepository
        private set

    /** The Meet room's client (item (c)): one repository over the
     *  entrance, keyed by whichever key the visitor holds — a
     *  member's fresh pass, or the troll session. Built per entry
     *  so the key source is the one in hand at the door. */
    fun meetRepository(memberKey: Boolean): com.macksie.app.meet.MeetRepository =
        com.macksie.app.meet.MeetRepository(
            BuildConfig.MACKSIE_ENTRANCE_BASE_URL,
            trollRepository,
            bondRepository,
            File(filesDir, "meet-media"),
            memberKey,
        )

    lateinit var memberRepository: com.macksie.app.data.MemberRepository
        private set

    /** LOG IN ONCE (completion item (g)): the device-join roads —
     *  this device asks at the door with its own EC key; a signed-in
     *  device approves with a signature from the same key. */
    lateinit var deviceJoinRepository: com.macksie.app.devices.DeviceJoinRepository
        private set

    /** MY FAMILY (completion item (g)): the family roads — bring a
     *  child in, link / unlink, graduate — on the home Core. */
    lateinit var familyRepository: com.macksie.app.family.FamilyRepository
        private set

    /** THE FAMILY VERSION (KIDS-MODE §§2, 3, 5): the mode's own
     *  roads — the standing, friends, reports, the dashboard,
     *  and a parent's hand on a child's pins — on the home Core. */
    lateinit var familyWorldRepository: com.macksie.app.familymode.FamilyWorldRepository
        private set

    /** MY LISTS (completion item (i)): the member's own planner
     *  — lists, habits, dues and reminders — on the home Core.
     *  Owner-only; a kid's lists are the kid's own business. */
    lateinit var plannerRepository: com.macksie.app.planner.PlannerRepository
        private set

    /** MY CONTACTS (run 9, Lane A wave 2): the member's own
     *  private address book on the home Core — list, add, edit,
     *  remove, and the phone-book import. Owner-only. */
    lateinit var contactsRepository: com.macksie.app.contacts.ContactsRepository
        private set

    /** NOTIFICATIONS (run 7): the member's own inbox on the home
     *  Core — owner-only, newest first. */
    lateinit var notificationsRepository: com.macksie.app.notifications.NotificationsRepository
        private set

    /** A reminder notification's tap lands here (run 7): the
     *  count rises, and the butterfly opens MY LISTS. The same
     *  shape as [homePulse]. */
    val plannerPulse = kotlinx.coroutines.flow.MutableStateFlow(0)

    /** THE HEARTHSTONE (space 5, BENEVOLENCE.md §7 slice B1):
     *  the Benevolence room — the place board, the cards, the
     *  lifecycle, the Book, and the Standing reading — on the
     *  home Core. Family accounts are refused at every road
     *  by the Core with the family sentence. */
    lateinit var benevolenceRepository: com.macksie.app.benevolence.BenevolenceRepository
        private set

    /** THE SPLIT (PROFIT-SHARING.md): one member's counted view
     *  of the gift pot on the home Core. A member road, not a
     *  porch road: the Core resolves it against the member's
     *  Bearer token, so it rides the session beside the other
     *  member repositories — never the anonymous entrance. */
    lateinit var splitRepository: com.macksie.app.split.SplitRepository
    lateinit var bankRepository: com.macksie.app.bank.BankRepository
    lateinit var savesRepository: com.macksie.app.saves.SavesRepository
    lateinit var phoneRepository: com.macksie.app.phone.PhoneRepository
        private set

    /** THE FAIR (space 21, COMPUTE-AND-STORAGE-MARKET.md
     *  §2 + §4 slice S1): the storage market — the board,
     *  my offer, my contracts, and the settlement records —
     *  on the home Core. Family accounts are refused at
     *  every road by the Core with the family sentence. */
    lateinit var fairRepository: com.macksie.app.fair.FairRepository
        private set

    /** THE WALL (Kit Wall W1): the kingdom's own app store —
     *  the shelf of kits, the take and the remove, and the
     *  Kart board — on the home Core. The repository holds
     *  the installed set standing (the full kingdom set
     *  until a road answers, the Core's own default). */
    lateinit var wallRepository: com.macksie.app.wall.WallRepository
        private set

    /** THE ROOMS (space 10): the chatrooms — open rooms,
     *  standing in them under a worn name, the kept stretch,
     *  and the pin — on the home Core. Family accounts are
     *  refused on every road by the Core with the family's
     *  own sentence, and the panel never stands for a kid. */
    lateinit var roomsRepository: com.macksie.app.rooms.RoomsRepository
        private set

    /** THE ARRANGEMENT (Modules Plan Wave 1, the drawing
     *  half): the member's layout file, read from the Core's
     *  arrangement road. This lane only draws it — arranging
     *  is made at the desktop's door for now. */
    lateinit var arrangementRepository: com.macksie.app.arrangement.ArrangementRepository
        private set

    /** TEDDY QUEST (TEDDY-QUEST.md §8, slice 1): KNOW's
     *  field shelf — the shelf, the catalog, the edit, the
     *  portrait queue, and the drop — on the home Core. The
     *  room stands for grown-ups and kids alike: space 4 is
     *  PRESENT in the family version, and the Core has no
     *  family refusal here. */
    lateinit var teddyRepository: com.macksie.app.teddy.TeddyRepository
        private set

    /** THE FAIR — COMPUTE (space 21, COMPUTE-AND-STORAGE-
     *  MARKET.md §1 + §4 slice C1): the compute market —
     *  the board of sellers, my offer, the jobs on both
     *  sides, and the settlement records — on the home
     *  Core, beside the storage market above. */
    lateinit var computeRepository: com.macksie.app.fair.ComputeRepository
        private set

    /** THE COMMONS (space 14; its door stands on the Commons panel):
     *  the place browser — the world tree, the rooms, the
     *  place boards, and declaring a home — on the home
     *  Core. Family accounts are refused at declare by the
     *  Core with the family sentence, and the Plaza panel
     *  that carries the door never stands in family mode. */
    lateinit var placesRepository: com.macksie.app.places.PlacesRepository
        private set

    /** THE BUSINESS DIRECTORY (BUSINESS-DIRECTORY.md §6):
     *  the Commons directory's face — businesses hung on the
     *  place tree, their pages, and their threads — on the
     *  home Core, reached through the Businesses door in the
     *  Commons place room. Family accounts are refused on
     *  every directory road by the Core with the directory's
     *  family sentence, and the Commons room that carries
     *  the door never stands in family mode. */
    lateinit var directoryRepository: com.macksie.app.directory.DirectoryRepository
        private set

    /** The Sentry (space 27): the member's opt-in location
     *  sharing with their invite circle — the repository is the
     *  road home, the controller is the one hand that keeps the
     *  room's switch, the Core's flag, and the sharing service
     *  agreeing. */
    lateinit var locationRepository: com.macksie.app.location.LocationRepository
        private set

    /** THE ROAD (space 28): navigation from the member's own
     *  region packs — the repository is the pack shelf's road
     *  home, the store is the packs this phone already holds. */
    lateinit var navRepository: com.macksie.app.nav.NavRepository
        private set

    lateinit var navPackStore: com.macksie.app.nav.PackStore
        private set

    lateinit var locationController: com.macksie.app.location.LocationController
        private set

    lateinit var beaconRuntime: BeaconRuntime
        private set

    lateinit var wakeRuntime: WakeRuntime
        private set

    /**
     * Launcher mode (Slice B): the HOME pulse. When the phone's
     * HOME press reaches the standing MainActivity (singleTask →
     * onNewIntent), the count rises and every grid screen folds
     * its open rooms back to the butterfly — pressing HOME lands
     * on the grid, the drawer one space away. Purely a navigation
     * heartbeat: no account state rides it.
     */
    val homePulse = kotlinx.coroutines.flow.MutableStateFlow(0)

    override fun onCreate() {
        super.onCreate()
        database = DatabaseFactory.create(this)
        val tokenStore = TokenStore(this)
        val api = ApiClient(BuildConfig.MACKSIE_API_BASE_URL)
        sessionManager = SessionManagerImpl(tokenStore, HttpRefreshTransport(api, tokenStore))
        authRepository = HttpAuthRepository(api, sessionManager, tokenStore)
        localTroll = com.macksie.app.troll.LocalTroll(
            prefs = com.macksie.app.troll.AndroidTrollPrefs(this),
            devicePublicKey = {
                com.macksie.app.security.DeviceKeyManager.ensureKeyPair()
                com.macksie.app.security.DeviceKeyManager.publicKeyBase64()
            },
        )
        val httpMessages = HttpMessagesRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
            RoomMessageRepository(database.messageDao(), database.contactDao()),
            database.messageDao(),
            File(filesDir, "talk-media"),
        )
        messageRepository = httpMessages
        seedsRepository = HttpSeedsRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        tableRepository = HttpTableRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        boardsRepository = HttpBoardsRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        joiningRepository = HttpJoiningRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        playRepository = HttpPlayRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        mailRepository = HttpMailRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        entranceRepository = HttpEntranceRepository(
            BuildConfig.MACKSIE_ENTRANCE_BASE_URL,
            File(filesDir, "porch-cache"),
        )
        playerHost = com.macksie.app.player.PlayerHost(this)
        iptvRepository = com.macksie.app.iptv.IptvRepository(
            BuildConfig.MACKSIE_ENTRANCE_BASE_URL,
        )
        iptvStore = com.macksie.app.iptv.IptvStore(filesDir)
        recordingsStore = com.macksie.app.iptv.RecordingsStore(filesDir)
        trollRepository = HttpTrollRepository(
            BuildConfig.MACKSIE_ENTRANCE_BASE_URL,
            TrollKeyStore(this),
        )
        podcastRepository = com.macksie.app.podcast.ShelfPodcastRepository(
            entranceRepository,
            File(filesDir, "podcast-shelf.json"),
        )
        heraldRepository = com.macksie.app.herald.ShelfHeraldRepository(
            entranceRepository,
            File(filesDir, "herald-shelf.json"),
        )
        callsRepository = com.macksie.app.calls.CallsRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        meetingsRepository = com.macksie.app.meetings.MeetingsRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        workRepository = com.macksie.app.work.WorkRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        papersRepository = com.macksie.app.papers.PapersRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        housesRepository = com.macksie.app.houses.HousesRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        ledgerRepository = com.macksie.app.ledger.LedgerRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        bondRepository = com.macksie.app.bond.BondRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        gameRepository = com.macksie.app.game.GameRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
            bloomSecret = run {
                val prefs = getSharedPreferences("macksie.field", MODE_PRIVATE)
                prefs.getString("bloom-secret", null) ?: run {
                    val bytes = ByteArray(24).also {
                        java.security.SecureRandom().nextBytes(it)
                    }
                    val made = bytes.joinToString("") { "%02x".format(it) }
                    prefs.edit().putString("bloom-secret", made).apply()
                    made
                }
            },
        )
        shopRepository = com.macksie.app.shop.ShopRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        libraryRepository = com.macksie.app.library.LibraryRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        ivyRepository = com.macksie.app.ivy.IvyRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        threadCommentsRepository = com.macksie.app.comments.ThreadCommentsRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        harpRepository = com.macksie.app.harp.HarpRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        trollShopRepository = com.macksie.app.shop.TrollShopRepository(
            BuildConfig.MACKSIE_ENTRANCE_BASE_URL,
        )
        memberRepository = com.macksie.app.data.MemberRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        deviceJoinRepository = com.macksie.app.devices.HttpDeviceJoinRepository(
            api,
            sessionManager,
            deviceClass = run {
                val uiMode = getSystemService(UI_MODE_SERVICE) as? android.app.UiModeManager
                if (uiMode?.currentModeType ==
                    android.content.res.Configuration.UI_MODE_TYPE_TELEVISION
                ) {
                    "tv"
                } else {
                    "phone"
                }
            },
            deviceName = listOf(
                android.os.Build.MANUFACTURER.orEmpty(),
                android.os.Build.MODEL.orEmpty(),
            ).joinToString(" ").trim().ifBlank { "This device" },
        )
        familyRepository = com.macksie.app.family.HttpFamilyRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        familyWorldRepository = com.macksie.app.familymode.HttpFamilyWorldRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        plannerRepository = com.macksie.app.planner.HttpPlannerRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        contactsRepository = com.macksie.app.contacts.HttpContactsRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        notificationsRepository = com.macksie.app.notifications.HttpNotificationsRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        benevolenceRepository = com.macksie.app.benevolence.HttpBenevolenceRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        splitRepository = com.macksie.app.split.HttpSplitRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        bankRepository = com.macksie.app.bank.HttpBankRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        savesRepository = com.macksie.app.saves.HttpSavesRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        phoneRepository = com.macksie.app.phone.HttpPhoneRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        fairRepository = com.macksie.app.fair.HttpFairRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        wallRepository = com.macksie.app.wall.HttpWallRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        roomsRepository = com.macksie.app.rooms.HttpRoomsRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        arrangementRepository = com.macksie.app.arrangement.HttpArrangementRepository(
            BuildConfig.MACKSIE_API_BASE_URL,
            sessionManager,
        )
        teddyRepository = com.macksie.app.teddy.HttpTeddyRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        computeRepository = com.macksie.app.fair.HttpComputeRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        placesRepository = com.macksie.app.places.HttpPlacesRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        directoryRepository = com.macksie.app.directory.HttpDirectoryRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        locationRepository = com.macksie.app.location.LocationRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        navRepository = com.macksie.app.nav.NavRepository(
            sessionManager,
            BuildConfig.MACKSIE_API_BASE_URL,
        )
        navPackStore = com.macksie.app.nav.PackStore(
            File(filesDir, "nav-packs"),
        )
        locationController = com.macksie.app.location.LocationController(
            this,
            locationRepository,
        )
        beaconRuntime = BeaconRuntime(this, BeaconKeysProvider(this))
        wakeRuntime = WakeRuntime(
            this,
            standingProvider = { authRepository.wakeStanding() },
            onWake = { httpMessages.syncNow() },
            // A reminder knock refreshes the planner and re-arms
            // the on-device alarms from the fresh data (run 7).
            onReminderWake = {
                com.macksie.app.planner.PlannerAlarmScheduler.refreshAndArm(this)
            },
        )
        wakeRuntime.resumeIfEnabled()
    }

    /**
     * The sound a member can send to a compute job (slice
     * C1): the Talk voice notes held on this phone (the
     * talk-media cache — notes recorded here and notes
     * heard here), and the sound files on the member's
     * Files shelf in the Library, read by name through
     * the library road. That is the whole picker in C1:
     * no other sound on the phone is offered.
     */
    suspend fun computeAudioChoices(): List<com.macksie.app.fair.ComputeAudio> {
        val choices = mutableListOf<com.macksie.app.fair.ComputeAudio>()
        val talkMedia = File(filesDir, "talk-media")
        val noteFiles = talkMedia.listFiles()
            ?.filter { file ->
                file.isFile && file.extension.lowercase() in
                    setOf("m4a", "mp4", "wav", "ogg", "mp3", "aac")
            }
            ?.sortedBy { it.name }
            ?: emptyList()
        for (file in noteFiles) {
            val bytes = runCatching { file.readBytes() }.getOrNull() ?: continue
            choices += com.macksie.app.fair.ComputeAudio(
                name = file.name,
                source = "Talk voice note",
                bytes = bytes,
                seconds = audioSeconds(file),
            )
        }
        runCatching {
            val (entries, _) = libraryRepository.files()
            for (entry in entries) {
                if (entry.kind != "audio" || entry.folder) continue
                val bytes = runCatching {
                    libraryRepository.bytes("files", entry.path)
                }.getOrNull() ?: continue
                choices += com.macksie.app.fair.ComputeAudio(
                    name = entry.name,
                    source = "Files shelf",
                    bytes = bytes,
                    seconds = 0.0,
                )
            }
        }
        return choices
    }

    /** A sound file's length in seconds, where the phone
     *  can read it; 0 where it cannot — the seller's
     *  runner measures its own for the meter. */
    private fun audioSeconds(file: File): Double = runCatching {
        val retriever = android.media.MediaMetadataRetriever()
        try {
            retriever.setDataSource(file.absolutePath)
            val millis = retriever.extractMetadata(
                android.media.MediaMetadataRetriever.METADATA_KEY_DURATION,
            )?.toLongOrNull() ?: 0L
            millis / 1000.0
        } finally {
            retriever.release()
        }
    }.getOrDefault(0.0)
}
