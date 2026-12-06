package com.macksie.app.ui.papers
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieTextButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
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
import com.macksie.app.papers.Paper
import com.macksie.app.papers.PapersRepository
import com.macksie.app.papers.PapersWords
import com.macksie.app.papers.VerifyAnswer
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

private enum class PapersTab { MINE, AGREEMENTS }
private enum class PapersView { LIST, WRITE_PAPER, WRITE_AGREEMENT }

/**
 * THE PAPERS (MEETINGS-AND-WORK.md §4.2, slice W2). The
 * member's document room, in two drawers: MY PAPERS — private
 * papers I own, and papers other members have granted to me —
 * and AGREEMENTS — the agreements I am party to, with their
 * signing state in plain words.
 *
 * A private paper is read by its owner, and by a named member
 * under a grant for a named time; every grant stands where the
 * owner can see it, and the owner can take it back. An
 * agreement's words are fixed when it is made; both parties
 * sign the same words with their device keys, and the signs
 * can be checked at any time. The honesty line stands on the
 * agreement's face: the signs prove who signed these exact
 * words, and when — what the words are worth in law is for a
 * court to say, not this app.
 *
 * Family accounts have no Papers at all (§5): the grid hides
 * this room's door wherever /me names the family standing,
 * and where it does not, the Core's family sentence stands as
 * this room's whole face, verbatim.
 */
@Composable
fun PapersScreen(
    papersRepository: PapersRepository,
    myName: String,
    onBack: () -> Unit,
) {
    val scope = rememberCoroutineScope()
    var tab by remember { mutableStateOf(PapersTab.MINE) }
    var view by remember { mutableStateOf(PapersView.LIST) }
    var papers by remember { mutableStateOf<List<Paper>>(emptyList()) }
    var selected by remember { mutableStateOf<Paper?>(null) }
    var verifyAnswer by remember { mutableStateOf<VerifyAnswer?>(null) }
    var loaded by remember { mutableStateOf(false) }
    var note by remember { mutableStateOf<String?>(null) }
    var familyRefusal by remember { mutableStateOf<String?>(null) }

    fun spokenFailure(error: Throwable) {
        val message = error.message ?: "The road is closed just now."
        if (message == PapersWords.FAMILY_SENTENCE) {
            familyRefusal = message
        } else if (note == null) {
            note = message
        }
    }

    fun loadAll() {
        scope.launch {
            runCatching { papersRepository.papers() }
                .onSuccess { papers = it }
                .onFailure { spokenFailure(it) }
            loaded = true
        }
    }
    LaunchedEffect(Unit) { loadAll() }

    fun act(block: suspend () -> Unit, after: () -> Unit = {}) {
        scope.launch {
            runCatching { block() }.fold(
                onSuccess = { after() },
                onFailure = { error ->
                    if (error.message == PapersWords.FAMILY_SENTENCE) {
                        familyRefusal = error.message
                    } else {
                        note = error.message
                    }
                },
            )
        }
    }

    fun openPaper(paper: Paper) {
        verifyAnswer = null
        selected = paper
        // Re-read the paper whole from its own road, so the
        // face stands on the Core's freshest answer.
        scope.launch {
            runCatching { papersRepository.paper(paper.id) }
                .onSuccess { selected = it }
                .onFailure { spokenFailure(it) }
        }
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        Row(modifier = Modifier.fillMaxWidth()) {
            MacksieTextButton(onClick = onBack) { Text("‹ THE BUTTERFLY", color = VioletPale) }
        }

        val refusal = familyRefusal
        if (refusal != null) {
            // The family backstop: the Core's own sentence,
            // whole, and nothing else on the face.
            Text(
                refusal,
                style = MaterialTheme.typography.bodyLarge,
                color = GoldPale,
            )
            return@Column
        }

        Text(
            "✎ THE PAPERS",
            style = MaterialTheme.typography.titleLarge,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Text(
            "Your private papers, and the agreements you sign with other members. " +
                "A private paper is read only by you, and by the people you grant it to. " +
                "An agreement is words two members sign with their device keys.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(16.dp))

        val paper = selected
        when {
            paper != null -> {
                if (paper.kind == "agreement") {
                    AgreementDetail(
                        paper = paper,
                        myName = myName,
                        verifyAnswer = verifyAnswer,
                        onBack = { selected = null },
                        onSign = {
                            act({ selected = papersRepository.sign(paper.id, paper.textHash) }) {
                                note = "You have signed. Your sign stands on the agreement."
                                verifyAnswer = null
                                loadAll()
                            }
                        },
                        onVerify = {
                            scope.launch {
                                runCatching { papersRepository.verify(paper.id) }
                                    .onSuccess { verifyAnswer = it }
                                    .onFailure { note = it.message }
                            }
                        },
                    )
                } else {
                    PrivateDetail(
                        paper = paper,
                        myName = myName,
                        onBack = { selected = null },
                        onEdit = { words ->
                            act({ selected = papersRepository.edit(paper.id, words) }) {
                                note = "The new words stand on the paper."
                                loadAll()
                            }
                        },
                        onGrant = { member, days ->
                            act({ selected = papersRepository.grant(paper.id, member, days) }) {
                                note = PapersWords.grantSentence(member, days)
                                loadAll()
                            }
                        },
                        onRevoke = { member ->
                            act({ selected = papersRepository.revokeGrant(paper.id, member) }) {
                                note = "$member can no longer read this paper."
                                loadAll()
                            }
                        },
                    )
                }
            }
            view == PapersView.WRITE_PAPER -> {
                WritePaperForm(
                    onBack = { view = PapersView.LIST },
                    onWrite = { title, words ->
                        act({ papersRepository.create(title, words) }) {
                            note = "Your paper is written. It is yours alone until you grant it."
                            view = PapersView.LIST
                            loadAll()
                        }
                    },
                )
            }
            view == PapersView.WRITE_AGREEMENT -> {
                WriteAgreementForm(
                    onBack = { view = PapersView.LIST },
                    onWrite = { other, title, words ->
                        act({ papersRepository.createAgreement(other, title, words) }) {
                            note = "The agreement is made. Its words cannot change now."
                            view = PapersView.LIST
                            loadAll()
                        }
                    },
                )
            }
            else -> {
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    MacksieButton(onClick = { tab = PapersTab.MINE }) { Text("MY PAPERS") }
                    MacksieButton(onClick = { tab = PapersTab.AGREEMENTS }) { Text("AGREEMENTS") }
                }
                note?.let { spoken ->
                    Spacer(Modifier.height(10.dp))
                    Text(spoken, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
                }
                Spacer(Modifier.height(16.dp))
                LazyColumn(
                    modifier = Modifier.weight(1f),
                    verticalArrangement = Arrangement.spacedBy(12.dp),
                ) {
                    when (tab) {
                        PapersTab.MINE -> mineFace(
                            papers = papers.filter { it.kind == "private" },
                            loaded = loaded,
                            onWrite = { view = PapersView.WRITE_PAPER },
                            onOpen = { openPaper(it) },
                        )
                        PapersTab.AGREEMENTS -> agreementsFace(
                            papers = papers.filter { it.kind == "agreement" },
                            loaded = loaded,
                            onWrite = { view = PapersView.WRITE_AGREEMENT },
                            onOpen = { openPaper(it) },
                        )
                    }
                }
            }
        }
    }
}

/** MY PAPERS: the papers I own, and the papers granted to me,
 *  each marked plainly as what it is. */
private fun androidx.compose.foundation.lazy.LazyListScope.mineFace(
    papers: List<Paper>,
    loaded: Boolean,
    onWrite: () -> Unit,
    onOpen: (Paper) -> Unit,
) {
    item {
        Text(
            "Papers you wrote, and papers other members have shared with you. " +
                "A paper you wrote is read by you alone, until you grant it to a named member for a named time.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onWrite) { Text("WRITE A PAPER") }
    }
    if (papers.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    "No papers stand here yet. Write the first one."
                } else {
                    "Your papers are being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(papers, key = { it.id }) { paper ->
        PaperRow(paper = paper, onOpen = { onOpen(paper) })
    }
}

/** AGREEMENTS: the agreements I am party to, each with its
 *  signing state in plain words. */
private fun androidx.compose.foundation.lazy.LazyListScope.agreementsFace(
    papers: List<Paper>,
    loaded: Boolean,
    onWrite: () -> Unit,
    onOpen: (Paper) -> Unit,
) {
    item {
        Text(
            "Agreements between you and one other member. The words are fixed when the agreement is made. " +
                "Both of you sign the same words.",
            style = MaterialTheme.typography.bodyMedium,
            color = VioletPale,
        )
        Spacer(Modifier.height(12.dp))
        MacksieButton(onClick = onWrite) { Text("WRITE AN AGREEMENT") }
    }
    if (papers.isEmpty()) {
        item {
            Text(
                if (loaded) {
                    "No agreements stand here yet."
                } else {
                    "Your agreements are being read…"
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
        }
    }
    items(papers, key = { it.id }) { paper ->
        PaperRow(paper = paper, onOpen = { onOpen(paper) })
    }
}

/** One paper on a list: its title, its kind, and its standing
 *  — granted to me, granted by me, or an agreement's signs. */
@Composable
private fun PaperRow(paper: Paper, onOpen: () -> Unit) {
    TabletPanel(modifier = Modifier.fillMaxWidth()) {
        Column(
            modifier = Modifier
                .fillMaxWidth()
                .clickable { onOpen() }
                .padding(12.dp),
        ) {
            Text(
                PapersWords.kindWords(paper.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                paper.title,
                style = MaterialTheme.typography.titleMedium,
                color = GoldPale,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                when {
                    paper.kind == "agreement" -> PapersWords.signingWords(paper)
                    paper.granted -> PapersWords.grantedToMeWords(paper)
                    paper.grants?.isNotEmpty() == true ->
                        "Yours. You have granted this paper to ${paper.grants.size} " +
                            if (paper.grants.size == 1) "person." else "people."
                    else -> "Yours. No one else can read it."
                },
                style = MaterialTheme.typography.bodySmall,
                color = VioletPale,
            )
        }
    }
}

/** The write-a-paper flow: a title and the words. */
@Composable
private fun WritePaperForm(
    onBack: () -> Unit,
    onWrite: (title: String, words: String) -> Unit,
) {
    var title by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
            }
            Text(
                "Write a paper. It is yours alone until you grant it to a named member for a named time.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            MacksieTextField(
                value = title,
                onValueChange = { if (it.length <= 120) title = it },
                label = "The paper's name (${title.length} of 120)",
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,
                value = words,
                onValueChange = { words = it },
                label = "The words of the paper",
                modifier = Modifier.fillMaxWidth(),
                minLines = 6,
            )
            Spacer(Modifier.height(16.dp))
            MacksieButton(
                onClick = { onWrite(title.trim(), words) },
                enabled = title.isNotBlank(),
            ) { Text("WRITE THIS PAPER") }
        }
    }
}

/** The write-an-agreement flow: the other member, a title,
 *  and the exact words both parties will sign. */
@Composable
private fun WriteAgreementForm(
    onBack: () -> Unit,
    onWrite: (other: String, title: String, words: String) -> Unit,
) {
    var other by remember { mutableStateOf("") }
    var title by remember { mutableStateOf("") }
    var words by remember { mutableStateOf("") }
    LazyColumn(verticalArrangement = Arrangement.spacedBy(8.dp)) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
            }
            Text(
                "Write an agreement with one other member. Read the words with care: " +
                    "once the agreement is made, the words cannot change, and both of you sign the same words.",
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            Spacer(Modifier.height(12.dp))
            MacksieTextField(
                value = other,
                onValueChange = { other = it },
                label = "The other member's name",
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            MacksieTextField(
                value = title,
                onValueChange = { if (it.length <= 120) title = it },
                label = "The agreement's name (${title.length} of 120)",
                modifier = Modifier.fillMaxWidth(),
                singleLine = true,
            )
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,
                value = words,
                onValueChange = { words = it },
                label = "The exact words of the agreement",
                modifier = Modifier.fillMaxWidth(),
                minLines = 6,
            )
            Spacer(Modifier.height(16.dp))
            MacksieButton(
                onClick = { onWrite(other.trim(), title.trim(), words) },
                enabled = other.isNotBlank() && title.isNotBlank(),
            ) { Text("MAKE THIS AGREEMENT") }
        }
    }
}

/** One private paper, whole. The owner reads and changes the
 *  words, sees every grant standing, grants, and takes grants
 *  back. A member who holds a grant reads only. */
@Composable
private fun PrivateDetail(
    paper: Paper,
    myName: String,
    onBack: () -> Unit,
    onEdit: (words: String) -> Unit,
    onGrant: (member: String, days: Long) -> Unit,
    onRevoke: (member: String) -> Unit,
) {
    val mine = paper.owner == myName
    var editWords by remember(paper.id) { mutableStateOf(paper.text) }
    var grantMember by remember(paper.id) { mutableStateOf("") }
    var grantDays by remember(paper.id) { mutableStateOf("") }
    val days = grantDays.toLongOrNull()
    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
            }
            Text(
                PapersWords.kindWords(paper.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                paper.title,
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            Text(
                if (mine) {
                    "Written by you."
                } else {
                    PapersWords.grantedToMeWords(paper)
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val day = PapersWords.dateWords(paper.createdAt)
            if (day.isNotBlank()) {
                Text(
                    "Written on $day.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }

        if (!mine) {
            // A granted paper is read-only: the words stand as
            // the owner wrote them, and no act stands here.
            item {
                Text(
                    paper.text,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
            }
        }

        if (mine) {
            item {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "THE WORDS",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    Text(
                        "Only you can change a private paper's words.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(singleLine = false,
                        value = editWords,
                        onValueChange = { editWords = it },
                        label = "The words of the paper",
                        modifier = Modifier.fillMaxWidth(),
                        minLines = 6,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = { onEdit(editWords) },
                        enabled = editWords != paper.text,
                    ) { Text("SAVE THE NEW WORDS") }
                }
            }
            item {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "WHO CAN READ THIS PAPER",
                        style = MaterialTheme.typography.titleMedium,
                        color = GoldPale,
                    )
                    Spacer(Modifier.height(4.dp))
                    val grants = paper.grants.orEmpty()
                    if (grants.isEmpty()) {
                        Text(
                            "No one but you can read this paper.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                    }
                    grants.forEach { grant ->
                        Spacer(Modifier.height(8.dp))
                        Text(
                            PapersWords.grantStandingWords(grant),
                            style = MaterialTheme.typography.bodyMedium,
                            color = VioletPale,
                        )
                        MacksieSecondaryButton(onClick = { onRevoke(grant.member) }) {
                            Text("TAKE THIS GRANT BACK")
                        }
                    }
                    Spacer(Modifier.height(12.dp))
                    Text(
                        "Grant this paper to a member. They can read it, and nothing more — " +
                            "they cannot change it, and they cannot pass it on.",
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(
                        value = grantMember,
                        onValueChange = { grantMember = it },
                        label = "The member's name",
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieTextField(
                        value = grantDays,
                        onValueChange = { grantDays = it.filter { ch -> ch.isDigit() } },
                        label = "How many days (1 to 365)",
                        modifier = Modifier.fillMaxWidth(),
                        singleLine = true,
                    )
                    val member = grantMember.trim()
                    if (member.isNotBlank() && days != null && days in 1..365) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            PapersWords.grantSentence(member, days),
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldBright,
                        )
                    }
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(
                        onClick = { onGrant(member, days ?: 0L) },
                        enabled = member.isNotBlank() && days != null && days in 1..365,
                    ) { Text("GRANT THIS PAPER") }
                }
            }
        }
    }
}

/** One agreement, whole: the two parties, the exact words and
 *  their mark, each party's standing, the sign act, the check,
 *  and the honesty line. */
@Composable
private fun AgreementDetail(
    paper: Paper,
    myName: String,
    verifyAnswer: VerifyAnswer?,
    onBack: () -> Unit,
    onSign: () -> Unit,
    onVerify: () -> Unit,
) {
    LazyColumn(verticalArrangement = Arrangement.spacedBy(12.dp)) {
        item {
            Row(modifier = Modifier.fillMaxWidth()) {
                MacksieTextButton(onClick = onBack) { Text("‹ BACK", color = VioletPale) }
            }
            Text(
                PapersWords.kindWords(paper.kind),
                style = MaterialTheme.typography.bodySmall,
                color = GoldBright,
            )
            Spacer(Modifier.height(2.dp))
            Text(
                paper.title,
                style = MaterialTheme.typography.titleLarge,
                color = GoldPale,
            )
            Spacer(Modifier.height(4.dp))
            val other = PapersWords.otherParty(paper, myName)
            Text(
                if (other != null) {
                    "An agreement between you and $other."
                } else {
                    "An agreement between ${paper.owner} and ${paper.other ?: "another member"}."
                },
                style = MaterialTheme.typography.bodyMedium,
                color = VioletPale,
            )
            val day = PapersWords.dateWords(paper.createdAt)
            if (day.isNotBlank()) {
                Text(
                    "Made on $day.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }

        item {
            Column(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "THE WORDS",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    PapersWords.FIXED_WORDS,
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    paper.text,
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    "The mark of these words: ${paper.textHash}",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
                Text(
                    "The mark is made from the words themselves. Change one letter, and the mark changes.",
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }

        item {
            Column(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "THE SIGNS",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(4.dp))
                Text(
                    PapersWords.signingWords(paper),
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldBright,
                )
                PapersWords.parties(paper).forEach { member ->
                    Spacer(Modifier.height(4.dp))
                    Text(
                        PapersWords.partyStandingWords(paper, member),
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                }
                Spacer(Modifier.height(8.dp))
                Text(
                    PapersWords.HONESTY,
                    style = MaterialTheme.typography.bodySmall,
                    color = VioletPale,
                )
            }
        }

        if (PapersWords.isParty(paper, myName) && !PapersWords.hasSigned(paper, myName)) {
            item {
                Column(modifier = Modifier.fillMaxWidth()) {
                    Text(
                        "Signing puts your device key's sign on these exact words. " +
                            "Anyone can check the sign against the words: change one letter, " +
                            "and the sign no longer reads true. You sign once, and the sign stands.",
                        style = MaterialTheme.typography.bodyMedium,
                        color = VioletPale,
                    )
                    Spacer(Modifier.height(8.dp))
                    MacksieButton(onClick = onSign) { Text("YES — SIGN THESE WORDS") }
                }
            }
        }

        item {
            Column(modifier = Modifier.fillMaxWidth()) {
                MacksieSecondaryButton(onClick = onVerify) { Text("CHECK THE SIGNS") }
                val answer = verifyAnswer
                if (answer != null) {
                    Spacer(Modifier.height(8.dp))
                    PapersWords.verifyWords(answer).forEach { line ->
                        Text(
                            line,
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldBright,
                        )
                    }
                }
            }
        }
    }
}
