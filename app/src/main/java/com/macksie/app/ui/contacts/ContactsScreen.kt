package com.macksie.app.ui.contacts
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton
import com.macksie.app.ui.theme.MacksieSecondaryButton

import android.Manifest
import android.content.pm.PackageManager
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import androidx.core.content.ContextCompat
import com.macksie.app.MacksieApp
import com.macksie.app.contacts.AndroidPhoneBookSource
import com.macksie.app.contacts.Contact
import com.macksie.app.contacts.ContactInput
import com.macksie.app.contacts.ContactLines
import com.macksie.app.contacts.ContactsImportLogic
import com.macksie.app.contacts.ContactsWire
import com.macksie.app.contacts.ContactsWords
import com.macksie.app.contacts.ImportOutcome
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext

/**
 * MY CONTACTS — the member's own address book, at the centre.
 * "Your address book. Only you can see it."
 * The book stands as rows; tapping one opens it in the form to
 * change or remove. The search reads names on this phone only.
 *
 * The phone-book import is an explicit act: nothing is read
 * until the member taps IMPORT FROM PHONE BOOK, the permission
 * is asked at that tap and never before, the member reads a
 * plain count and confirms before anything is sent, and a
 * "no" leaves the manual book fully usable.
 */
@Composable
fun ContactsScreen(onBack: () -> Unit) {
    val context = LocalContext.current
    val app = context.applicationContext as MacksieApp
    val repo = app.contactsRepository
    val scope = rememberCoroutineScope()

    var contacts by remember { mutableStateOf<List<Contact>?>(null) }
    var note by remember { mutableStateOf<String?>(null) }
    var query by remember { mutableStateOf("") }

    // The form: a new contact, or the one standing open for edit.
    var editingId by remember { mutableStateOf<String?>(null) }
    var formName by remember { mutableStateOf("") }
    var formPhones by remember { mutableStateOf("") }
    var formEmails by remember { mutableStateOf("") }
    var formAddress by remember { mutableStateOf("") }
    var formNote by remember { mutableStateOf("") }

    // The import: people read and waiting on the member's word.
    var pendingImport by remember { mutableStateOf<ImportOutcome.Ready?>(null) }
    var importing by remember { mutableStateOf(false) }

    fun clearForm() {
        editingId = null
        formName = ""
        formPhones = ""
        formEmails = ""
        formAddress = ""
        formNote = ""
    }

    fun reload() {
        scope.launch {
            runCatching { repo.contacts() }.fold(
                onSuccess = { contacts = it },
                onFailure = { note = it.message ?: "Your contacts could not be read." },
            )
        }
    }

    /** Read the phone book (permission already standing) and
     *  put the plan in front of the member: a count to confirm,
     *  or the plain words for an empty book. */
    fun readPhoneBook() {
        scope.launch {
            val device = withContext(Dispatchers.IO) {
                runCatching { AndroidPhoneBookSource(context).read() }.getOrDefault(emptyList())
            }
            when (val outcome = ContactsImportLogic.plan(true, device)) {
                is ImportOutcome.Ready -> pendingImport = outcome
                is ImportOutcome.NothingToImport -> note = outcome.words
                is ImportOutcome.Denied -> note = outcome.words
            }
        }
    }

    val permissionLauncher = rememberLauncherForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            readPhoneBook()
        } else {
            // The denied road, in plain words — decided by the
            // same logic the suites walk.
            val outcome = ContactsImportLogic.plan(false, emptyList())
            if (outcome is ImportOutcome.Denied) note = outcome.words
        }
    }

    fun startImport() {
        pendingImport = null
        note = null
        val granted = ContextCompat.checkSelfPermission(
            context, Manifest.permission.READ_CONTACTS,
        ) == PackageManager.PERMISSION_GRANTED
        if (granted) readPhoneBook()
        else permissionLauncher.launch(Manifest.permission.READ_CONTACTS)
    }

    LaunchedEffect(Unit) { reload() }

    Column(
        modifier = Modifier.fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieButton(onClick = onBack) { Text("← The centre") }
        Spacer(Modifier.height(16.dp))
        Text(ContactsWords.TITLE, style = MaterialTheme.typography.titleLarge, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(ContactsWords.INTRO, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(16.dp))

        val standing = contacts
        if (standing == null) {
            Text("Your contacts are being read…", style = MaterialTheme.typography.bodySmall, color = VioletPale)
        } else {
            Text(ContactsWords.countWords(standing.size), style = MaterialTheme.typography.bodySmall, color = VioletPale)
            Spacer(Modifier.height(8.dp))
            MacksieTextField(singleLine = false,
                value = query,
                onValueChange = { query = it },
                label = "Search your contacts by name",
                modifier = Modifier.fillMaxWidth(),
            )
            Spacer(Modifier.height(12.dp))
            val shown = ContactsWire.filterByName(standing, query)
            if (standing.isEmpty()) {
                Text(ContactsWords.EMPTY_WORDS, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            } else if (shown.isEmpty()) {
                Text(ContactsWords.NO_MATCH_WORDS, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
            } else {
                shown.forEach { contact ->
                    MacksieButton(
                        onClick = {
                            editingId = contact.id
                            formName = contact.name
                            formPhones = ContactLines.entriesToLines(contact.phones)
                            formEmails = ContactLines.entriesToLines(contact.emails)
                            formAddress = contact.address ?: ""
                            formNote = contact.note ?: ""
                        },
                        modifier = Modifier.fillMaxWidth(),
                    ) {
                        val line = contact.phones.firstOrNull() ?: contact.emails.firstOrNull() ?: ""
                        Text(if (line.isEmpty()) contact.name else "${contact.name} — $line")
                    }
                    Spacer(Modifier.height(8.dp))
                }
            }
        }

        Spacer(Modifier.height(16.dp))
        Text(
            if (editingId != null) "Change this contact" else "Add a contact",
            style = MaterialTheme.typography.titleMedium, color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = formName,
            onValueChange = { formName = it },
            label = "Name",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = formPhones,
            onValueChange = { formPhones = it },
            label = "Phone numbers, one on each line",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = formEmails,
            onValueChange = { formEmails = it },
            label = "Email addresses, one on each line",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = formAddress,
            onValueChange = { formAddress = it },
            label = "Address",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(singleLine = false,
            value = formNote,
            onValueChange = { formNote = it },
            label = "Note",
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        Row {
            MacksieButton(onClick = {
                val input = ContactInput(
                    name = formName.trim(),
                    phones = ContactLines.linesToEntries(formPhones),
                    emails = ContactLines.linesToEntries(formEmails),
                    address = formAddress.trim().ifEmpty { null },
                    note = formNote.trim().ifEmpty { null },
                )
                if (input.name.isEmpty()) {
                    note = "A contact needs a name."
                    return@MacksieButton
                }
                val editing = editingId
                scope.launch {
                    runCatching {
                        if (editing != null) repo.edit(editing, input) else repo.create(input)
                    }.fold(
                        onSuccess = {
                            note = if (editing != null) "The change stands." else "The contact stands in your book."
                            clearForm()
                            reload()
                        },
                        onFailure = { note = it.message ?: "That did not work." },
                    )
                }
            }) { Text(if (editingId != null) "Save the change" else "Add the contact") }
            if (editingId != null) {
                Spacer(Modifier.width(12.dp))
                MacksieSecondaryButton(onClick = { clearForm() }) { Text("Stop changing") }
            }
        }
        if (editingId != null) {
            Spacer(Modifier.height(8.dp))
            MacksieSecondaryButton(onClick = {
                val id = editingId ?: return@MacksieSecondaryButton
                scope.launch {
                    runCatching { repo.remove(id) }.fold(
                        onSuccess = {
                            note = "The contact is removed."
                            clearForm()
                            reload()
                        },
                        onFailure = { note = it.message ?: "That did not work." },
                    )
                }
            }) { Text("Remove this contact") }
        }

        Spacer(Modifier.height(24.dp))
        Text("Your phone book", style = MaterialTheme.typography.titleMedium, color = GoldPale)
        Spacer(Modifier.height(8.dp))
        Text(ContactsWords.IMPORT_INTRO, style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        Spacer(Modifier.height(8.dp))
        val pending = pendingImport
        if (pending == null) {
            MacksieButton(onClick = { startImport() }, enabled = !importing) {
                Text(ContactsWords.IMPORT_BUTTON)
            }
        } else {
            Text(pending.confirmWords, style = MaterialTheme.typography.bodyMedium, color = GoldBright)
            Spacer(Modifier.height(8.dp))
            Row {
                MacksieButton(
                    onClick = {
                        importing = true
                        scope.launch {
                            var imported = 0
                            var failure: String? = null
                            for (chunk in pending.chunks) {
                                val taken = runCatching { repo.importChunk(chunk) }.getOrElse {
                                    failure = it.message ?: ContactsWords.IMPORT_FAILED_WORDS
                                    null
                                }
                                if (taken == null) break
                                imported += taken
                            }
                            importing = false
                            pendingImport = null
                            note = when {
                                failure == null -> ContactsWords.importedWords(imported)
                                imported > 0 -> "${ContactsWords.importedWords(imported)} Then it stopped: $failure"
                                else -> failure
                            }
                            reload()
                        }
                    },
                    enabled = !importing,
                ) { Text("Import them") }
                Spacer(Modifier.width(12.dp))
                MacksieSecondaryButton(onClick = { pendingImport = null }, enabled = !importing) {
                    Text("Do not import")
                }
            }
        }
        Spacer(Modifier.height(24.dp))
    }
}
