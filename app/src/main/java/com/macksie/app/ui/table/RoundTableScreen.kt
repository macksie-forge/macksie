package com.macksie.app.ui.table
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.graphics.Bitmap
import android.graphics.BitmapFactory
import android.graphics.Paint
import androidx.compose.foundation.Image
import androidx.compose.runtime.produceState
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.layout.ContentScale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.tween
import androidx.compose.foundation.Canvas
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
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.lifecycle.ViewModel
import androidx.lifecycle.viewModelScope
import androidx.lifecycle.viewmodel.compose.viewModel
import androidx.lifecycle.viewmodel.initializer
import androidx.lifecycle.viewmodel.viewModelFactory
import com.macksie.app.MacksieApp
import com.macksie.app.table.TableCase
import com.macksie.app.table.TableLedgerEntry
import com.macksie.app.table.courtLine
import com.macksie.app.table.TableRepository
import com.macksie.app.table.TableSnapshot
import com.macksie.app.table.HuntRecord
import com.macksie.app.table.DarkRoom
import com.macksie.app.table.HttpTableRepository
import com.macksie.app.table.TableAccounting
import com.macksie.app.ui.theme.Brass
import com.macksie.app.ui.theme.TextSecondary
import com.macksie.app.ui.theme.GlassVioletBottom
import com.macksie.app.ui.theme.GlassVioletTop
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.IndigoDeep
import com.macksie.app.ui.theme.InkOnGold
import com.macksie.app.ui.theme.Starlight
import com.macksie.app.ui.theme.Hairline
import com.macksie.app.ui.theme.ErrorRed
import com.macksie.app.ui.theme.VioletPale
import kotlin.math.cos
import kotlin.math.sin
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.SharingStarted
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.stateIn
import kotlinx.coroutines.launch

/** The house easing curve (the Tablet standard: cubic-bezier(.22,.61,.21,1)). */
private val TableEasing = CubicBezierEasing(0.22f, 0.61f, 0.21f, 1f)

class RoundTableViewModel(private val table: TableRepository) : ViewModel() {

    val snapshot: StateFlow<TableSnapshot?> = table.observeTable()
        .stateIn(viewModelScope, SharingStarted.WhileSubscribed(5_000), null)

    private val _error = MutableStateFlow<String?>(null)
    val error: StateFlow<String?> = _error
    private val _huntRecords = MutableStateFlow<Map<Long, HuntRecord>>(emptyMap())
    val huntRecords: StateFlow<Map<Long, HuntRecord>> = _huntRecords

    /** The Dark Side room (the Centre, run #10): null until
     *  first read. A child's read fails with the Core's 404 —
     *  the room that does not exist's own answer — and stands
     *  here as standing "none", with the same words. */
    private val _darkRoom = MutableStateFlow<DarkRoom?>(null)
    val darkRoom: StateFlow<DarkRoom?> = _darkRoom
    fun loadDarkRoom() {
        viewModelScope.launch {
            runCatching { table.darkRoom() }
                .onSuccess { _darkRoom.value = it }
                .onFailure { failure ->
                    val code = (failure as? HttpTableRepository.HttpFailure)?.code
                    _darkRoom.value = if (code == 404) {
                        DarkRoom(standing = "none", line = "No room by that name.")
                    } else {
                        DarkRoom(standing = "dark", line = failure.message ?: "The room did not answer.")
                    }
                }
        }
    }
    fun flagDark(itemId: Long) = act { table.flagDark(itemId); loadDarkRoom() }

    private fun act(block: suspend () -> Unit) {
        viewModelScope.launch {
            runCatching { block() }.onFailure { _error.value = it.message ?: "The Table refused." }
                .onSuccess { _error.value = null }
        }
    }
    fun setSeat(sit: Boolean) = act { table.setSeat(sit) }
    fun vote(caseId: Long, verdict: String, reason: String = "", ground: String? = null) =
        act { table.vote(caseId, verdict, reason, ground) }
    fun appeal(caseId: Long) = act { table.appeal(caseId) }
    fun carry(caseId: Long) = act { table.carry(caseId) }
    fun appealVote(caseId: Long, verdict: String, reason: String) = act { table.appealVote(caseId, verdict, reason) }
    fun statement(caseId: Long, words: String) = act { table.statement(caseId, words) }
    fun huntRecord(caseId: Long) {
        viewModelScope.launch {
            runCatching { table.huntRecord(caseId) }.onFailure { _error.value = it.message ?: "The Table refused." }
                .onSuccess { rec -> _huntRecords.value = _huntRecords.value + (caseId to rec) }
        }
    }
    fun huntChecklist(caseId: Long, step: String) {
        viewModelScope.launch {
            runCatching { table.huntChecklist(caseId, step) }.onFailure { _error.value = it.message ?: "The Table refused." }
                .onSuccess { ev ->
                    val cur = _huntRecords.value[caseId]
                    if (cur != null) _huntRecords.value = _huntRecords.value + (caseId to cur.copy(evidence = ev))
                }
        }
    }
}

fun groundPlain(ground: String?): String = when (ground) {
    "illegality" -> "Illegality"
    "targeted_harassment" -> "Targeted harassment"
    "spam_fraud" -> "Spam or fraud"
    "kids_space" -> "A kids'-space breach"
    "gate_violation" -> "Behind the wrong gate"
    else -> ground ?: ""
}
fun groundKey(plain: String): String = when (plain) {
    "Illegality" -> "illegality"
    "Targeted harassment" -> "targeted_harassment"
    "Spam or fraud" -> "spam_fraud"
    "A kids'-space breach" -> "kids_space"
    else -> "gate_violation"
}
val GROUND_OPTIONS = listOf("Illegality", "Targeted harassment", "Spam or fraud", "A kids'-space breach", "Behind the wrong gate")
fun categoryPlain(category: String?): String = when (category) {
    "child_safety" -> "child safety"
    "violence_threat", "threat_of_violence" -> "a threat of violence"
    "plainly_illegal", "illegal" -> "plainly illegal"
    else -> category?.replace('_', ' ') ?: "child safety"
}
fun sanctionPlain(sanction: String?): String = when (sanction) {
    "removal" -> "the words are removed"
    "warning" -> "a formal warning"
    "demotion" -> "the mask"
    "restoration" -> "the mask lifts"
    "ban" -> "the account is banned"
    else -> sanction ?: ""
}
fun fmtDate(unix: Long?): String {
    if (unix == null) return ""
    val fmt = java.text.SimpleDateFormat("d MMM, HH:mm", java.util.Locale.UK)
    return fmt.format(java.util.Date(unix * 1000))
}
fun ageWords(openedAt: Long?): String {
    if (openedAt == null) return ""
    val secs = (System.currentTimeMillis() / 1000 - openedAt).coerceAtLeast(0)
    return when {
        secs < 3600 -> "opened ${secs / 60} minutes ago"
        secs < 86400 -> "opened ${secs / 3600} hours ago"
        else -> "opened ${secs / 86400} days ago"
    }
}
fun shortHash(hash: String?): String {
    if (hash.isNullOrBlank()) return ""
    return hash.take(8) + "…"
}


/**
 * The Round Table: where bad things are judged. The table itself
 * is drawn first — a gold ring on glass, one seat per member
 * around the rim, lit for those who have chosen to sit and dim
 * for those who have not. Below it, the open cases with their
 * verdicts to speak, and beneath everything the ledger: every
 * opening and every verdict, in order, for everyone to see.
 * Nothing here needs the founder; the verdicts carry themselves
 * out at the Core the moment they land.
 */
@Composable
fun RoundTableScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val vm: RoundTableViewModel = viewModel(
        factory = viewModelFactory {
            initializer { RoundTableViewModel(app.tableRepository) }
        },
    )
    val snapshot by vm.snapshot.collectAsState()
    val errorLine by vm.error.collectAsState()
    val huntRecords by vm.huntRecords.collectAsState()
    val darkRoom by vm.darkRoom.collectAsState()
    LaunchedEffect(Unit) { vm.loadDarkRoom() }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) {
                Text("The Butterfly", color = VioletPale)
            }
        }
        Text("The round table", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(
            "Where bad things are judged. There is no head at this table: " +
                "sit if you will judge, rise when you will not.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))

        val table = snapshot
        if (table == null) {
            Text(
                "The Table is being set…",
                style = MaterialTheme.typography.bodyLarge,
                color = VioletPale,
            )
            return@Column
        }

        TheTable(
            snapshot = table,
            modifier = Modifier
                .fillMaxWidth()
                .aspectRatio(1.25f),
        )
        Spacer(Modifier.height(12.dp))
        if (table.seated) {
            MacksieSecondaryButton(
                onClick = { vm.setSeat(false) },
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Leave the table") }
            Spacer(Modifier.height(8.dp))
            Text(
                "You sit at the Table. Your verdict counts.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        } else {
            MacksieButton(
                onClick = { vm.setSeat(true) },
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Take your seat") }
            Spacer(Modifier.height(8.dp))
            Text(
                "You do not sit. The cases and the ledger are still yours to read.",
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
        Spacer(Modifier.height(16.dp))

        LazyColumn(
            modifier = Modifier.weight(1f),
            verticalArrangement = Arrangement.spacedBy(12.dp),
        ) {
            if (errorLine != null) {
                item {
                    Text(errorLine!!, style = MaterialTheme.typography.bodyMedium, color = GoldPale)
                }
            }
            item {
                Text(
                    "Open cases",
                    style = MaterialTheme.typography.labelMedium,
                    color = GoldPale,
                )
            }
            if (table.openCases.isEmpty()) {
                item {
                    Text(
                        "No case stands open. The Table is quiet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(table.openCases, key = { it.id }) { case ->
                CaseRow(snapshot = table, case = case, vm = vm, huntRecord = huntRecords[case.id], libraryRepository = app.libraryRepository)
            }
            if (table.openAppeals.isNotEmpty()) {
                item {
                    Spacer(Modifier.height(8.dp))
                    Text("Appeals before the table", style = MaterialTheme.typography.labelMedium, color = GoldPale)
                }
                items(table.openAppeals, key = { "appeal-" + it.id }) { case ->
                    AppealRow(snapshot = table, case = case, vm = vm)
                }
            }
            if (table.appealable.isNotEmpty()) {
                item {
                    Spacer(Modifier.height(8.dp))
                    Text("Your words that were removed", style = MaterialTheme.typography.labelMedium, color = GoldPale)
                }
                items(table.appealable, key = { "appealable-" + it.id }) { case ->
                    Column(modifier = Modifier.fillMaxWidth()) {
                        Hairline(); Spacer(Modifier.height(8.dp))
                        if (case.isHunt) {
                            Text("The words are sealed. The Table judges the act, never shows the thing.", style = MaterialTheme.typography.bodyMedium, color = Starlight)
                        } else {
                            Text("“${case.body}”", style = MaterialTheme.typography.bodyMedium, color = Starlight)
                        }
                        Spacer(Modifier.height(8.dp))
                        MacksieButton(onClick = { vm.appeal(case.id) }) { Text("Appeal — ask a fresh panel") }
                    }
                }
            }
            item {
                Spacer(Modifier.height(8.dp))
                Text(
                    "THE LEDGER",
                    style = MaterialTheme.typography.labelMedium,
                    color = GoldPale,
                )
            }
            if (table.ledger.isEmpty()) {
                item {
                    Text(
                        "Nothing is written yet.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
            }
            items(table.ledger, key = { it.seq }) { entry ->
                Column {
                    Hairline()
                    Spacer(Modifier.height(8.dp))
                    LedgerLine(entry)
                }
            }
            item {
                Spacer(Modifier.height(8.dp))
                Text("Accounting", style = MaterialTheme.typography.labelMedium, color = GoldPale)
                Spacer(Modifier.height(4.dp))
                AccountingBlock(table.accounting)
            }
            item {
                Spacer(Modifier.height(16.dp))
                Text("The dark side — the centre", style = MaterialTheme.typography.labelMedium, color = GoldPale)
                Spacer(Modifier.height(4.dp))
                Text(
                    "Heaven and Hell: what the Table weighed here was lawful, but flagged — kept only behind the gate, marked red. What the law forbids is never sent here; it is removed.",
                    style = MaterialTheme.typography.bodySmall, color = VioletPale,
                )
            }
            val room = darkRoom
            if (room == null) {
                item { Text("The room is being read…", style = MaterialTheme.typography.bodyMedium, color = VioletPale) }
            } else if (room.standing != "lit") {
                item { Text(room.line, style = MaterialTheme.typography.bodyMedium, color = VioletPale) }
            } else {
                if (room.items.isEmpty()) {
                    item { Text("Nothing stands in the dark. The gate has nothing to guard.", style = MaterialTheme.typography.bodyMedium, color = VioletPale) }
                }
                items(room.items, key = { "dark-" + it.id }) { item ->
                    Column(modifier = Modifier.fillMaxWidth()) {
                        Hairline(); Spacer(Modifier.height(8.dp))
                        if (item.markedRed) {
                            Text("■ Marked red", style = MaterialTheme.typography.labelMedium, color = ErrorRed)
                            Spacer(Modifier.height(4.dp))
                        }
                        Text("“${item.body}”", style = MaterialTheme.typography.bodyMedium, color = Starlight)
                        Spacer(Modifier.height(4.dp))
                        Text("Spoken by ${item.author} · cast by Case ${item.caseId}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
                        Spacer(Modifier.height(4.dp))
                        MacksieSecondaryButton(onClick = { vm.flagDark(item.id) }) { Text("Flag — harassment is moderated even here") }
                    }
                }
            }
        }
    }
}

/**
 * The table itself: a glass-violet disc inside a gold ring, a
 * small mark at the centre where no one sits, and one seat per
 * member around the rim. The pair sit across from each other;
 * any further member takes the next seat evenly. A seat is lit
 * gold — breathing gently on the house curve — while its member
 * sits, and dim glass while they have chosen not to.
 */
@Composable
private fun TheTable(snapshot: TableSnapshot, modifier: Modifier = Modifier) {
    val roster = remember(snapshot.member, snapshot.seats, snapshot.cases, snapshot.ledger) {
        rosterOf(snapshot)
    }
    val transition = rememberInfiniteTransition(label = "tableGlow")
    val glow by transition.animateFloat(
        initialValue = 0.55f,
        targetValue = 1f,
        animationSpec = infiniteRepeatable(
            tween(1700, easing = TableEasing),
            RepeatMode.Reverse,
        ),
        label = "seatGlow",
    )
    val initialPaint = remember {
        Paint().apply {
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
        }
    }
    val namePaint = remember {
        Paint().apply {
            textAlign = Paint.Align.CENTER
            isAntiAlias = true
        }
    }

        val cGlassTop = GlassVioletTop
        val cGoldBright = GoldBright
        val cGoldPale = GoldPale
        val cGlassBottom = GlassVioletBottom
        val cInkOnGold = InkOnGold
        val cVioletPale = VioletPale
        val cMuted = TextSecondary
    Canvas(modifier = modifier) {
        val minDim = minOf(size.width, size.height)
        val center = Offset(size.width / 2, size.height / 2)
        val tableRadius = minDim * 0.23f
        val orbit = minDim * 0.32f
        val seatRadius = minDim * 0.075f

        // The disc: flat surface (modern system, 2026-11-30 —
        // the retired disc was glass violet lit from its heart).
        drawCircle(
            color = cGlassTop,
            radius = tableRadius,
            center = center,
        )
        // The rim: one accent ring, a fainter graphite ring beyond it.
        drawCircle(
            color = cGoldBright,
            radius = tableRadius,
            center = center,
            style = Stroke(width = 3f),
        )
        drawCircle(
            color = cMuted.copy(alpha = 0.35f),
            radius = tableRadius * 1.08f,
            center = center,
            style = Stroke(width = 1.2f),
        )
        // The centre mark: a small ring around a point of gold —
        // the place where no one sits.
        drawCircle(
            color = cGoldPale.copy(alpha = 0.75f),
            radius = tableRadius * 0.17f,
            center = center,
            style = Stroke(width = 1.6f),
        )
        drawCircle(color = cGoldBright, radius = tableRadius * 0.05f, center = center)

        roster.forEachIndexed { index, name ->
            val angle = -Math.PI.toFloat() / 2 + index * (2 * Math.PI.toFloat() / roster.size)
            val unit = Offset(cos(angle), sin(angle))
            val seat = Offset(center.x + unit.x * orbit, center.y + unit.y * orbit)
            val sitting = name in snapshot.seats
            if (sitting) {
                drawCircle(
                    color = cGoldBright.copy(alpha = 0.22f * glow),
                    radius = seatRadius * 1.55f,
                    center = seat,
                )
                drawCircle(color = cGoldBright, radius = seatRadius, center = seat)
                drawCircle(
                    color = cGoldPale,
                    radius = seatRadius,
                    center = seat,
                    style = Stroke(width = 2f),
                )
            } else {
                drawCircle(
                    color = cGlassBottom.copy(alpha = 0.9f),
                    radius = seatRadius,
                    center = seat,
                )
                drawCircle(
                    color = cMuted.copy(alpha = 0.55f),
                    radius = seatRadius,
                    center = seat,
                    style = Stroke(width = 1.4f),
                )
            }
            initialPaint.color = (if (sitting) cInkOnGold else cVioletPale).toArgb()
            initialPaint.textSize = seatRadius * 0.95f
            drawContext.canvas.nativeCanvas.drawText(
                name.first().uppercase(),
                seat.x,
                seat.y - (initialPaint.descent() + initialPaint.ascent()) / 2,
                initialPaint,
            )
            namePaint.color = (if (sitting) cGoldPale else cVioletPale).toArgb()
            namePaint.textSize = minDim * 0.042f
            val nameOffset = seatRadius + namePaint.textSize * 0.95f
            val namePos = Offset(seat.x + unit.x * nameOffset, seat.y + unit.y * nameOffset)
            drawContext.canvas.nativeCanvas.drawText(
                name,
                namePos.x,
                namePos.y - (namePaint.descent() + namePaint.ascent()) / 2,
                namePaint,
            )
        }
    }
}

/**
 * Who has a seat drawn: the asking member and the other member
 * of the pair first — across from each other — then anyone else
 * the Table's record names, in the order they appear.
 */
private fun rosterOf(snapshot: TableSnapshot): List<String> {
    val names = linkedSetOf<String>()
    names += snapshot.member
    names += if (snapshot.member == "dame") "knight" else "dame"
    names += snapshot.seats
    snapshot.cases.forEach { case ->
        names += case.from
        names += case.flaggedBy
    }
    snapshot.ledger.forEach { entry -> names += entry.actor }
    return names.toList()
}

/**
 * One open case: the flagged words shown plainly, who spoke
 * them and who brought them, the verdicts spoken so far, and
 * the two verdicts to give — or the one line that says why
 * they are not yours to give.
 */
@Composable
private fun CaseRow(snapshot: TableSnapshot, case: TableCase, vm: RoundTableViewModel, huntRecord: HuntRecord? = null, libraryRepository: com.macksie.app.library.LibraryRepository? = null) {
    val me = snapshot.member
    val reason = when {
        case.from == me -> "Your own words. You do not judge them."
        case.votes.any { it.member == me } -> "Your verdict is already spoken."
        // A chapter's case is judged by its own bench, not by
        // the founding seats: the founding seat line would lie
        // here, so the buttons stand and the court's own
        // refusal speaks for a hand that is not on the bench.
        !snapshot.seated && case.courtKind != "chapter" -> "You are not seated. Take your seat to judge."
        else -> null
    }
    var reasonText by remember(case.id) { mutableStateOf("") }
    var chosenGround by remember(case.id) { mutableStateOf<String?>(null) }
    var groundWarning by remember(case.id) { mutableStateOf(false) }
    var photoReasonWarning by remember(case.id) { mutableStateOf(false) }
    var showChips by remember(case.id) { mutableStateOf(false) }
    var statementText by remember(case.id) { mutableStateOf("") }
    val isOrdinary = !case.isConduct && !case.isHunt && (case.kind.isBlank() || case.kind == "ordinary")
    Column(modifier = Modifier.fillMaxWidth()) {
        Hairline()
        Spacer(Modifier.height(12.dp))
        Text("Case ${case.id}", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        courtLine(case)?.let { line ->
            Spacer(Modifier.height(4.dp))
            Text(line, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        if (case.courtKind == "chapter" && case.status == "open") {
            // The steward's carry (Slice 3): housekeeping, not
            // judgement — the place's steward or council may
            // carry the case up; the Core refuses any other
            // hand in its own sentence.
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = { vm.carry(case.id) }) {
                Text("Carry this case to the founding table")
            }
        }
        Spacer(Modifier.height(4.dp))
        if (case.isHunt) {
            Text("The hunt — ${categoryPlain(case.category)}", style = MaterialTheme.typography.bodyLarge, color = Starlight)
            Spacer(Modifier.height(4.dp))
            if (!case.contentHash.isNullOrBlank()) {
                Text("the words' mark: ${shortHash(case.contentHash)}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
                Spacer(Modifier.height(4.dp))
            }
            Text("The words are sealed. The Table judges the act, never shows the thing.", style = MaterialTheme.typography.bodyMedium, color = Starlight)
            if (case.quarantined) {
                Spacer(Modifier.height(4.dp))
                Text("The words stand quarantined — out of sight, kept whole.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            }
        } else if (case.isConduct) {
            Text(
                when (case.kind) {
                    "warning" -> "⚠ A WARNING — against ${case.from}"
                    "demotion" -> "ᚦ A DEMOTION — the mask, against ${case.from}"
                    else -> "A RESTORATION — ${case.from} knocks to climb back"
                },
                style = MaterialTheme.typography.bodyLarge, color = Starlight,
            )
            Spacer(Modifier.height(4.dp))
            Text("The reason, as written: “${case.body}”", style = MaterialTheme.typography.bodyMedium, color = Starlight)
            if (case.cited.isNotEmpty()) {
                Spacer(Modifier.height(4.dp))
                Text("It cites: " + case.cited.joinToString(", ") { "case $it" }, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            if (case.flaggedBy.isNotBlank()) {
                Spacer(Modifier.height(4.dp))
                Text("Brought by ${case.flaggedBy}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
        } else if (case.isPhoto) {
            // A photo case (Teddy Quest slice 3): the
            // photograph itself, its specimen, its asker,
            // and the house screen's sentences. The seated
            // judge one thing only: object only?
            Text("A photo for the public shelf", style = MaterialTheme.typography.bodyLarge, color = Starlight)
            Spacer(Modifier.height(4.dp))
            // The Core's card carries the evidence sentence as
            // the body: the specimen's name, the photo's path,
            // who brought it, and the screen's flag sentences
            // ride inside it, in plain words.
            val specimenName = case.photoSpecimenName?.ifBlank { null } ?: "The photograph"
            if (case.body.isNotBlank()) {
                Text(case.body, style = MaterialTheme.typography.bodyMedium, color = Starlight)
                Spacer(Modifier.height(4.dp))
            }
            val ownerName = case.photoOwner?.ifBlank { null } ?: case.from.ifBlank { null }
            if (ownerName != null) {
                Spacer(Modifier.height(4.dp))
                Text("Put here by $ownerName", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            val asker = case.photoAskedBy?.ifBlank { null } ?: case.flaggedBy.ifBlank { null }
            if (asker != null) {
                Spacer(Modifier.height(4.dp))
                Text("Asked for the public shelf by $asker", style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
            val path = case.photoPath
            if (libraryRepository != null && !path.isNullOrBlank()) {
                Spacer(Modifier.height(8.dp))
                val bitmap by rememberTablePhotoBitmap(libraryRepository, path)
                val shown = bitmap
                if (shown != null) {
                    Image(
                        bitmap = shown.asImageBitmap(),
                        contentDescription = specimenName,
                        contentScale = ContentScale.Crop,
                        modifier = Modifier.fillMaxWidth().aspectRatio(4f / 3f),
                    )
                } else {
                    Text("The photograph is on its way…", style = MaterialTheme.typography.bodySmall, color = VioletPale)
                }
            }
            if (case.screenFlags.isNotEmpty()) {
                Spacer(Modifier.height(4.dp))
                Text("The house's first look: ${case.screenFlags.joinToString(" ")}", style = MaterialTheme.typography.bodyMedium, color = Starlight)
            }
            Spacer(Modifier.height(4.dp))
            Text("Keep speaks YES — the photo goes public. NO holds it back, and your written reason becomes the soft words on the owner's card. The screen flags; it never clears — yours is the verdict.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        } else {
            Text("“${case.body}”", style = MaterialTheme.typography.bodyLarge, color = Starlight)
            Spacer(Modifier.height(4.dp))
            Text("Spoken by ${case.from} · brought by ${case.flaggedBy}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        if (case.panel.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("The lot drew: ${case.panel.joinToString(", ")} — any member may recompute the draw.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        if (case.clockStage != null) {
            Spacer(Modifier.height(4.dp))
            val age = ageWords(case.openedAtUnix)
            val clockLine = when {
                case.clockOverdue -> "The clock has run out — the Table owes this case its verdict."
                case.clockStage == "hunt_review" -> "the Hunt's review is due by ${fmtDate(case.clockDueAt)}"
                case.clockStage == "appeal" -> "the appeal is due by ${fmtDate(case.clockDueAt)}"
                else -> "the verdict is due by ${fmtDate(case.clockDueAt)}"
            }
            Text(listOf(age, clockLine).filter { it.isNotBlank() }.joinToString("·"), style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        if (case.votes.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            case.votes.forEach { v ->
                val line = buildString {
                    append("${v.member} — ${v.verdict}")
                    val g = v.ground ?: case.decidedGround
                    if (v.verdict == "remove" && g != null) append("· ${groundPlain(g)}")
                    if (v.reason.isNotBlank()) append("— “${v.reason}”")
                }
                Text(line, style = MaterialTheme.typography.bodySmall, color = VioletPale)
            }
        }
        // Statements
        case.statements.forEach { s ->
            Spacer(Modifier.height(4.dp))
            Text("${s.member}, a side of this case: “${s.words}”", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        val canSpeakStatement = (me == case.from || me == case.flaggedBy) && (case.status == "open" || case.appeal?.status == "open")
        if (canSpeakStatement) {
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,value = statementText, onValueChange = { statementText = it }, label = "Your statement", modifier = Modifier.fillMaxWidth())
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = { if (statementText.isNotBlank()) vm.statement(case.id, statementText) }) { Text("Speak my statement") }
        }
        // Hunt sealed record
        val canReadHunt = case.isHunt && (me in snapshot.duty || me in case.panel)
        if (canReadHunt) {
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = { vm.huntRecord(case.id) }) { Text("Read the sealed record") }
            if (huntRecord != null) {
                HuntRecordExpansion(record = huntRecord, isDuty = me in snapshot.duty, vm = vm)
            }
        }
        Spacer(Modifier.height(12.dp))
        MacksieTextField(singleLine = false,value = reasonText, onValueChange = { reasonText = it }, label = "Your reason, written", modifier = Modifier.fillMaxWidth())
        Spacer(Modifier.height(8.dp))
        if (showChips && isOrdinary) {
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                // chips as small buttons in two rows via column
            }
            Column(verticalArrangement = Arrangement.spacedBy(4.dp)) {
                GROUND_OPTIONS.forEach { opt ->
                    MacksieSecondaryButton(onClick = { chosenGround = groundKey(opt); groundWarning = false }) {
                        Text(if (chosenGround == groundKey(opt)) "● $opt" else opt)
                    }
                }
            }
            Spacer(Modifier.height(8.dp))
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { vm.vote(case.id, "keep", reasonText, null) }, enabled = reason == null) {
                Text(if (case.isPhoto) "Yes — object only" else "Keep")
            }
            MacksieButton(onClick = {
                if (case.isPhoto) {
                    // A photo NO holds the photo back, and the
                    // written reason becomes the soft words on
                    // the owner's card — so it must be written.
                    if (reasonText.isBlank()) { photoReasonWarning = true } else { vm.vote(case.id, "remove", reasonText, null) }
                } else if (isOrdinary) {
                    showChips = true
                    if (chosenGround == null) { groundWarning = true } else { vm.vote(case.id, "remove", reasonText, chosenGround) }
                } else {
                    vm.vote(case.id, "remove", reasonText, null)
                }
            }, enabled = reason == null) { Text(if (case.isPhoto) "No" else "Remove") }
        }
        if (case.canCast) {
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(
                onClick = { vm.vote(case.id, "cast", reasonText, null) },
                enabled = reason == null,
                modifier = Modifier.fillMaxWidth(),
            ) { Text("Cast to the Dark Side — lawful, but behind the gate") }
        }
        if (photoReasonWarning) {
            Spacer(Modifier.height(8.dp))
            Text("Write the reason first — it becomes the kind words on the owner's card.", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        }
        if (groundWarning) {
            Spacer(Modifier.height(8.dp))
            Text("A removal names its ground first.", style = MaterialTheme.typography.bodySmall, color = GoldPale)
        }
        if (reason != null) {
            Spacer(Modifier.height(8.dp))
            Text(reason, style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
    }
}

@Composable
private fun HuntRecordExpansion(record: HuntRecord, isDuty: Boolean, vm: RoundTableViewModel) {
    Column(modifier = Modifier.fillMaxWidth()) {
        Spacer(Modifier.height(8.dp))
        val ev = record.evidence
        Text("Preserved by ${ev.preservedBy ?: "—"} · ${fmtDate(ev.preservedAtUnix)}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        Spacer(Modifier.height(4.dp))
        val reportLine = if (record.report.procedure == "counsel_pending") "Report: the procedure is set with legal counsel and is not yet set." else "Report: ${record.report.procedure}"
        Text(reportLine, style = MaterialTheme.typography.bodySmall, color = VioletPale)
        if (record.report.note.isNotBlank()) {
            Text(record.report.note, style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        Spacer(Modifier.height(4.dp))
        Text("preservation confirmed by ${ev.checklist.preservationConfirmedBy ?: "not yet"} · freeze confirmed by ${ev.checklist.freezeConfirmedBy ?: "not yet"} · verified by ${ev.checklist.verifiedBy ?: "not yet"}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        if (isDuty) {
            Spacer(Modifier.height(8.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                MacksieSecondaryButton(onClick = { vm.huntChecklist(record.caseId, "preservation") }) { Text("Preservation") }
                MacksieSecondaryButton(onClick = { vm.huntChecklist(record.caseId, "freeze") }) { Text("Freeze") }
                MacksieSecondaryButton(onClick = { vm.huntChecklist(record.caseId, "verify") }) { Text("Verify") }
            }
        }
        ev.accessLog.forEach { a ->
            Spacer(Modifier.height(4.dp))
            Text("${a.member} ${a.what.ifBlank { "read the record"}} · ${fmtDate(a.atUnix)}", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
    }
}

@Composable
private fun AppealRow(snapshot: TableSnapshot, case: TableCase, vm: RoundTableViewModel) {
    var reasonText by remember(case.id) { mutableStateOf("") }
    Column(modifier = Modifier.fillMaxWidth()) {
        Hairline(); Spacer(Modifier.height(8.dp))
        Text("CASE ${case.id} — appeal by ${case.appeal?.by ?: ""}", style = MaterialTheme.typography.labelMedium, color = GoldPale)
        Spacer(Modifier.height(4.dp))
        if (case.isHunt) {
            Text("The words are sealed. The Table judges the act, never shows the thing.", style = MaterialTheme.typography.bodyMedium, color = Starlight)
        } else {
            Text("“${case.body}”", style = MaterialTheme.typography.bodyMedium, color = Starlight)
        }
        val appeal = case.appeal
        if (appeal != null && appeal.panel.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("The lot drew: ${appeal.panel.joinToString(", ")} — any member may recompute the draw.", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        appeal?.votes?.forEach { v ->
            Spacer(Modifier.height(4.dp))
            Text("${v.member} — ${v.verdict}" + if (v.reason.isNotBlank()) "— “${v.reason}”" else "", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,value = reasonText, onValueChange = { reasonText = it }, label = "Your reason, written", modifier = Modifier.fillMaxWidth())
        Spacer(Modifier.height(8.dp))
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            MacksieButton(onClick = { vm.appealVote(case.id, "restore", reasonText) }) { Text("Restore") }
            MacksieButton(onClick = { vm.appealVote(case.id, "uphold", reasonText) }) { Text("Uphold") }
        }
    }
}

@Composable
private fun AccountingBlock(acc: TableAccounting) {
    Column {
        Text("Cases opened: ${acc.casesOpened} · verdicts: ${acc.verdicts} (removed ${acc.removals}, kept ${acc.keeps}, cast ${acc.casts}) · the Hunt has ridden ${acc.huntQuarantines + acc.huntEscalations} times · appeals: ${acc.appealsOpened} opened, ${acc.appealsRestored} restored, ${acc.appealsUpheld} upheld", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        if (acc.byGround.isNotEmpty()) {
            Spacer(Modifier.height(4.dp))
            Text("Verdicts by ground: " + acc.byGround.entries.joinToString(", ") { "${groundPlain(it.key)} ${it.value}" }, style = MaterialTheme.typography.bodySmall, color = VioletPale)
        }
    }
}

/** One line of the public ledger, in the order it was written. */
@Composable
private fun LedgerLine(entry: TableLedgerEntry) {
    val casePart = if (entry.caseId == 0L) "the words" else "Case ${entry.caseId}"
    val text = when (entry.kind) {
        "case_opened" -> "${entry.seq} · Case ${entry.caseId} opened · brought by ${entry.actor}"
        "verdict" -> buildString {
            append("${entry.seq} · $casePart — ${(entry.verdict ?: "decided").uppercase()}")
            if (entry.verdict == "keep") append("· weighed and cleared")
            if (entry.verdict == "cast") append("· cast to the Dark Side")
            if (entry.ground != null) append("· ground: ${groundPlain(entry.ground)}")
            if (!entry.reason.isNullOrBlank()) append("· “${entry.reason}”")
            if (entry.panel.isNotEmpty()) append("· panel: ${entry.panel.joinToString(", ")}")
            append("· spoken by ${entry.actor}")
            if (entry.sanction != null && entry.sanction != "removal") append("· the sentence: ${sanctionPlain(entry.sanction)}")
            else if (entry.sanction == "removal") append("· the sentence: ${sanctionPlain(entry.sanction)}")
            entry.minorityNotes.forEach { append("· minority: $it") }
        }
        "appeal_opened" -> "${entry.seq} · $casePart — APPEAL OPENED · by ${entry.actor}"
        "appeal_verdict" -> buildString {
            append("${entry.seq} · $casePart — APPEAL ${(entry.appealVerdict ?: entry.verdict ?: "").uppercase()}")
            if (!entry.reason.isNullOrBlank()) append("· “${entry.reason}”")
            if (entry.panel.isNotEmpty()) append("· panel: ${entry.panel.joinToString(", ")}")
            append("· spoken by ${entry.actor}")
        }
        "hunt_quarantine" -> "${entry.seq} · $casePart — THE HUNT QUARANTINES · ${categoryPlain(entry.category)} · mark ${shortHash(entry.contentHash)} · by ${entry.actor}"
        "hunt_escalation" -> "${entry.seq} · $casePart — THE HUNT TAKES IT UP · ${categoryPlain(entry.category)} · mark ${shortHash(entry.contentHash)} · by ${entry.actor}"
        "carried" -> "${entry.seq} · $casePart — carried to the founding table · by ${entry.actor}"
        "collapsed" -> "${entry.seq} · $casePart — the words fold (net sink ${entry.netSink ?: entry.markCounts.sink})"
        "uncollapsed" -> "${entry.seq} · $casePart — the words stand again"
        else -> "${entry.seq} · $casePart — ${entry.kind} · spoken by ${entry.actor}"
    }
    Text(
        text,
        style = MaterialTheme.typography.bodyMedium,
        color = if (entry.verdict == "remove") GoldPale else VioletPale,
    )
}

/** A photo case's photograph, fetched through the Library
 *  and decoded sampled, the way the Teddy faces fetch theirs. */
@Composable
private fun rememberTablePhotoBitmap(
    repository: com.macksie.app.library.LibraryRepository,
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
