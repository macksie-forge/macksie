package com.macksie.app.ui.family
import com.macksie.app.ui.theme.MacksieTextField
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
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
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import com.macksie.app.MacksieApp
import com.macksie.app.family.FamilyView
import com.macksie.app.ui.theme.GoldBright
import com.macksie.app.ui.theme.GoldPale
import com.macksie.app.ui.theme.TabletPanel
import com.macksie.app.ui.theme.VioletPale
import kotlinx.coroutines.launch

/**
 * MY FAMILY — the centre's family face (KIDS-MODE.md).
 *
 * As a parent: BRING A CHILD IN (a name, a birth year, and the
 * attestation spoken as a YES), your children with every linked
 * parent shown, LINK ME (the second parent's road), UNLINK ME
 * (your own link only, at once), and GRADUATE per child — which
 * the child accepts in their own words, on their own device.
 *
 * As a young member with a graduation standing: the offer is
 * spoken plainly, in words a kid understands, with one YES.
 */
@Composable
fun FamilyScreen(onBack: () -> Unit) {
    val app = LocalContext.current.applicationContext as MacksieApp
    val repository = app.familyRepository
    val scope = rememberCoroutineScope()

    var view by remember { mutableStateOf<FamilyView?>(null) }
    var note by remember { mutableStateOf<String?>(null) }

    var childName by remember { mutableStateOf("") }
    var birthYearText by remember { mutableStateOf("") }
    var attested by remember { mutableStateOf<Boolean?>(null) }
    var broughtIn by remember { mutableStateOf<com.macksie.app.family.FamilyBringIn?>(null) }
    var linkName by remember { mutableStateOf("") }
    var linkAttested by remember { mutableStateOf<Boolean?>(null) }
    var graduateAsk by remember { mutableStateOf<String?>(null) }
    var dashChild by remember { mutableStateOf<String?>(null) }

    fun apply(result: Result<FamilyView>, success: String? = null) {
        result.fold(
            onSuccess = {
                view = it
                if (success != null) note = success
            },
            onFailure = { note = it.message ?: "The family road could not be walked." },
        )
    }

    LaunchedEffect(Unit) {
        apply(runCatching { repository.family() })
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 24.dp, vertical = 16.dp),
    ) {
        MacksieButton(onClick = onBack) { Text("← The centre") }
        Spacer(Modifier.height(16.dp))
        Text("My family", style = MaterialTheme.typography.titleLarge, color = GoldPale)
        note?.let {
            Spacer(Modifier.height(8.dp))
            Text(it, style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }

        // The young member's own road: a graduation stands offered.
        if (view?.myGraduationStanding == true) {
            Spacer(Modifier.height(24.dp))
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "You can stand on your own now.",
                    style = MaterialTheme.typography.titleMedium,
                    color = GoldBright,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    "Your parent says you are ready to hold your own account, " +
                        "with no one watching over it. Your things stay yours. " +
                        "Say YES if you want this.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = VioletPale,
                )
                Spacer(Modifier.height(12.dp))
                MacksieButton(
                    onClick = {
                        scope.launch {
                            apply(
                                runCatching { repository.acceptGraduation() },
                                "You stand on your own now.",
                            )
                        }
                    },
                    modifier = Modifier.fillMaxWidth(),
                ) { Text("Yes") }
            }
        }

        Spacer(Modifier.height(24.dp))
        Text("Bring a child in", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = childName,
            onValueChange = { childName = it },
            label = "The child's name",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        MacksieTextField(
            value = birthYearText,
            onValueChange = { birthYearText = it.filter { ch -> ch.isDigit() }.take(4) },
            label = "Birth year",
            singleLine = true,
            keyboardOptions = KeyboardOptions(keyboardType = KeyboardType.Number),
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        Text(
            "This is my child, or a child in my care. I am responsible for this account.",
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = { attested = true }) { Text("Yes") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = { attested = false }) { Text("No") }
        }
        if (attested == true) {
            Spacer(Modifier.height(8.dp))
            Text("You said YES.", style = MaterialTheme.typography.bodySmall, color = GoldBright)
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            enabled = attested == true && childName.isNotBlank() &&
                (birthYearText.toIntOrNull() ?: 0) > 1900,
            onClick = {
                val year = birthYearText.toIntOrNull() ?: return@MacksieButton
                scope.launch {
                    runCatching { repository.bringIn(childName.trim(), year, true) }.fold(
                        onSuccess = { result ->
                            broughtIn = result
                            note = "${result.child} stands in your family now."
                            childName = ""
                            birthYearText = ""
                            attested = null
                            apply(runCatching { repository.family() })
                        },
                        onFailure = {
                            note = it.message ?: "The child could not be brought in."
                        },
                    )
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Bring them in") }
        broughtIn?.let { result ->
            // The child's own door word, shown exactly once —
            // the invite hand-off, in the family's words.
            Spacer(Modifier.height(12.dp))
            TabletPanel(modifier = Modifier.fillMaxWidth()) {
                Text(
                    "Give this code to ${result.child} yourself. It opens their door, once — and it will not be shown again.",
                    style = MaterialTheme.typography.bodyMedium,
                    color = GoldPale,
                )
                Spacer(Modifier.height(8.dp))
                Text(
                    result.code,
                    style = MaterialTheme.typography.titleLarge,
                    color = GoldBright,
                )
                Spacer(Modifier.height(12.dp))
                MacksieButton(onClick = { broughtIn = null }) { Text("Done") }
            }
        }

        Spacer(Modifier.height(24.dp))
        Text("Link me to a child", style = MaterialTheme.typography.titleMedium, color = GoldBright)
        Spacer(Modifier.height(8.dp))
        Text(
            "The second parent's road: name a child in this house, and your link stands beside the first parent's.",
            style = MaterialTheme.typography.bodySmall,
            color = VioletPale,
        )
        Spacer(Modifier.height(8.dp))
        MacksieTextField(
            value = linkName,
            onValueChange = { linkName = it },
            label = "The child's name",
            singleLine = true,
            modifier = Modifier.fillMaxWidth(),
        )
        Spacer(Modifier.height(12.dp))
        Text(
            "This is my child, or a child in my care.",
            style = MaterialTheme.typography.bodyMedium,
            color = GoldPale,
        )
        Spacer(Modifier.height(8.dp))
        Row {
            MacksieButton(onClick = { linkAttested = true }) { Text("Yes") }
            Spacer(Modifier.width(12.dp))
            MacksieButton(onClick = { linkAttested = false }) { Text("No") }
        }
        Spacer(Modifier.height(12.dp))
        MacksieButton(
            enabled = linkName.isNotBlank() && linkAttested == true,
            onClick = {
                scope.launch {
                    apply(
                        runCatching { repository.link(linkName.trim(), true) },
                        "You are linked to ${linkName.trim()} now.",
                    )
                }
            },
            modifier = Modifier.fillMaxWidth(),
        ) { Text("Link me") }

        Spacer(Modifier.height(24.dp))
        val family = view
        if (family == null) {
            Text("Your family is being read…", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else if (family.children.isEmpty()) {
            Text("No children stand in your family yet.", style = MaterialTheme.typography.bodyMedium, color = VioletPale)
        } else {
            family.children.forEach { child ->
                Spacer(Modifier.height(12.dp))
                TabletPanel(modifier = Modifier.fillMaxWidth()) {
                    Text(child.name, style = MaterialTheme.typography.titleMedium, color = GoldBright)
                    Spacer(Modifier.height(4.dp))
                    Text(
                        buildString {
                            child.birthYear?.let { append("Born $it · ") }
                            append(
                                if (child.linkedParents.isEmpty()) {
                                    "No parents linked"
                                } else {
                                    "Linked parents: ${child.linkedParents.joinToString(", ")}"
                                },
                            )
                        },
                        style = MaterialTheme.typography.bodySmall,
                        color = VioletPale,
                    )
                    if (child.graduationStanding) {
                        Spacer(Modifier.height(8.dp))
                        Text(
                            "A graduation stands offered — it waits on ${child.name}'s own YES.",
                            style = MaterialTheme.typography.bodySmall,
                            color = GoldPale,
                        )
                    }
                    Spacer(Modifier.height(12.dp))
                    MacksieButton(
                        onClick = { dashChild = if (dashChild == child.name) null else child.name },
                        modifier = Modifier.fillMaxWidth(),
                    ) { Text("The dashboard") }
                    Spacer(Modifier.height(12.dp))
                    Row {
                        MacksieButton(
                            onClick = {
                                scope.launch {
                                    apply(
                                        runCatching { repository.unlink(child.name) },
                                        "Your link to ${child.name} is gone. Only yours — no one else's.",
                                    )
                                }
                            },
                        ) { Text("Unlink me") }
                        Spacer(Modifier.width(12.dp))
                        if (!child.graduationStanding) {
                            MacksieButton(onClick = { graduateAsk = child.name }) { Text("Graduate") }
                        }
                    }
                    if (graduateAsk == child.name) {
                        Spacer(Modifier.height(12.dp))
                        Text(
                            "Offer ${child.name} their graduation? They accept it themselves, " +
                                "in their own words, before anything changes.",
                            style = MaterialTheme.typography.bodyMedium,
                            color = GoldPale,
                        )
                        Spacer(Modifier.height(8.dp))
                        Row {
                            MacksieButton(
                                onClick = {
                                    graduateAsk = null
                                    scope.launch {
                                        apply(
                                            runCatching { repository.graduate(child.name) },
                                            "The graduation stands offered to ${child.name}.",
                                        )
                                    }
                                },
                            ) { Text("Yes") }
                            Spacer(Modifier.width(12.dp))
                            MacksieButton(onClick = { graduateAsk = null }) { Text("No") }
                        }
                    }
                }
            }
        }
        dashChild?.let { name ->
            Spacer(Modifier.height(24.dp))
            ParentDashboardSection(childName = name)
        }
        Spacer(Modifier.height(24.dp))
    }
}
