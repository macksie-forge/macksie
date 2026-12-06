package com.macksie.home

import android.content.Context
import android.net.Uri
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.Image
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.aspectRatio
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

private val GRANTABLE_CAPABILITIES = listOf(
    "ComMessageSend",
    "PicAlbumRead",
    "PicAlbumContribute",
    "FilesResourceRead",
    "BackupFragmentStore",
    "BackupRestoreAssist",
    "RecoveryGuardianParticipate",
)

/**
 * Kin — pairing, relationships, grants, permission sentences, requests
 * awaiting decision, and review/end as distinct actions.
 */
@Composable
fun KinScreen(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()
    val myIdentity = repository.coreInfo?.identity ?: ""

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(modifier = Modifier.height(12.dp))

        SectionHeader("PAIR THIS PHONE TO A NODE")
        PairPhoneCard(repository, context, reportStatus)

        SectionHeader("PAIR A DEVICE TO THIS PHONE")
        PairThisPhoneCard(repository, reportStatus)

        SectionHeader("REQUESTS AWAITING YOUR DECISION")
        RequestsCard(repository, myIdentity, reportStatus)

        SectionHeader("RELATIONSHIPS")
        RelationshipsCard(repository, myIdentity, reportStatus)

        SectionHeader("GRANTS")
        GrantsCard(repository, myIdentity, reportStatus)
    }
}

// ===== Pair this phone to a node =====

@Composable
private fun PairPhoneCard(
    repository: MacksieRepository,
    context: Context,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    var url by remember { mutableStateOf(repository.coreUrl) }
    var code by remember { mutableStateOf("") }
    var scanned by remember { mutableStateOf<Pair<String, String>?>(null) }

    val imagePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult

        scope.launch {
            val bitmap = runCatching {
                context.contentResolver.openInputStream(uri)?.use { stream ->
                    android.graphics.BitmapFactory.decodeStream(stream)
                }
            }.getOrNull()

            val payload = bitmap?.let { QrCode.decode(it) }
            val parsed = payload?.let { QrCode.parsePairPayload(it) }

            if (parsed != null) {
                url = parsed.first
                code = parsed.second
                scanned = parsed
                reportStatus("Scanned pairing QR from ${parsed.first}")
            } else {
                reportStatus("No Macksie pairing QR found in that image")
            }
        }
    }

    MacksieCard(title = null) {
        Text(
            text = "Start pairing from the private desktop dashboard, then " +
                "enter its six-digit code here — or scan a Macksie pairing QR " +
                "from a screenshot.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        OutlinedTextField(
            value = url,
            onValueChange = { value -> url = value },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Node URL") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(12.dp))

        OutlinedTextField(
            value = code,
            onValueChange = { value ->
                code = value.filter(Char::isDigit).take(6)
            },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Six-digit pairing code") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(12.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                enabled = !repository.busy && code.length == 6,
                modifier = Modifier.weight(1f),
                onClick = {
                    repository.updateCoreUrl(url)
                    repository.busyRun(scope, {
                        repository.pair(code)
                    }, reportStatus)
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("PAIR PHONE", fontWeight = FontWeight.Black)
            }

            Button(
                enabled = !repository.busy,
                modifier = Modifier.weight(1f),
                onClick = { imagePicker.launch("image/*") },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("SCAN QR", fontWeight = FontWeight.Black)
            }
        }

        scanned?.let { (scannedUrl, scannedCode) ->
            Spacer(modifier = Modifier.height(8.dp))

            Text(
                text = "Scanned: $scannedUrl · code $scannedCode",
                color = MacksieMuted,
            )
        }

        if (repository.usingEmbeddedCore) {
            Spacer(modifier = Modifier.height(8.dp))

            Text(
                text = "Pairing a phone writes to the node's trusted-device " +
                    "list. Point the URL at the node's LAN Core (7332).",
                color = MacksieMuted,
            )
        }
    }
}

// ===== Pair a device to this phone =====

@Composable
private fun PairThisPhoneCard(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val context = LocalContext.current

    var showQr by remember { mutableStateOf(false) }

    MacksieCard(title = null) {
        Text(
            text = "Your phone's embedded Core can pair a desktop or another " +
                "phone. Generate a one-time code here and enter it on that " +
                "device.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        Button(
            enabled = !repository.busy && repository.usingEmbeddedCore,
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                repository.busyRun(scope, {
                    repository.startOwnPairing()
                }) { result ->
                    reportStatus(result)
                    showQr = result.startsWith("Pairing code")
                }
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("GENERATE CODE", fontWeight = FontWeight.Black)
        }

        repository.ownPairingCode?.let { pairingCode ->
            Spacer(modifier = Modifier.height(14.dp))

            Text(
                text = pairingCode.code,
                color = MacksieYellow,
                fontSize = 34.sp,
                fontWeight = FontWeight.Black,
            )

            Text(
                text = "Enter this code on the device you're pairing. " +
                    "Expires at ${pairingCode.expiresAtUnix}.",
                color = MacksieMuted,
            )

            if (showQr) {
                Spacer(modifier = Modifier.height(12.dp))

                val qrPayload = QrCode.encodePairPayload(
                    repository.coreUrl,
                    pairingCode.code,
                )

                val bitmap = remember(qrPayload) { QrCode.encode(qrPayload) }

                bitmap?.let {
                    Image(
                        bitmap = it.asImageBitmap(),
                        contentDescription = "Macksie pairing QR",
                        modifier = Modifier
                            .fillMaxWidth()
                            .aspectRatio(1f),
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "Other Macksie apps can scan this QR instead " +
                            "of typing the code.",
                        color = MacksieMuted,
                    )
                }
            }
        }
    }
}

// ===== Requests awaiting decision =====

@Composable
private fun RequestsCard(
    repository: MacksieRepository,
    myIdentity: String,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    val requests = repository.relationships.filter { relationship ->
        relationship.isProposed &&
            relationship.partyBIdentity == myIdentity
    }

    if (requests.isEmpty()) {
        Text(
            text = "Nothing waiting for you. Declining one never requires " +
                "an explanation.",
            color = MacksieMuted,
        )

        return
    }

    requests.forEach { request ->
        Card(
            colors = CardDefaults.cardColors(containerColor = MacksiePanel),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Column(modifier = Modifier.padding(14.dp)) {
                Text(
                    text = request.otherLabel(myIdentity),
                    color = Color.White,
                    fontWeight = FontWeight.Bold,
                )

                Text(
                    text = "wants to recognize you as Kin (${request.state})",
                    color = MacksieMuted,
                )

                Spacer(modifier = Modifier.height(10.dp))

                Row(
                    modifier = Modifier.fillMaxWidth(),
                    horizontalArrangement = Arrangement.spacedBy(8.dp),
                ) {
                    Button(
                        enabled = !repository.busy,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            repository.busyRun(scope, {
                                repository.respondRelationship(
                                    relationshipId = request.relationshipId,
                                    label = "family",
                                    accepted = true,
                                )
                            }, reportStatus)
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieGood,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text("ACCEPT", fontWeight = FontWeight.Black)
                    }

                    Button(
                        enabled = !repository.busy,
                        modifier = Modifier.weight(1f),
                        onClick = {
                            repository.busyRun(scope, {
                                repository.respondRelationship(
                                    relationshipId = request.relationshipId,
                                    label = "",
                                    accepted = false,
                                )
                            }, reportStatus)
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieDanger,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text("DECLINE", fontWeight = FontWeight.Black)
                    }
                }
            }
        }
    }
}

// ===== Relationships =====

@Composable
private fun RelationshipsCard(
    repository: MacksieRepository,
    myIdentity: String,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    var showPropose by remember { mutableStateOf(false) }
    var recipientIdentity by remember { mutableStateOf("") }
    var proposerLabel by remember { mutableStateOf("") }

    val relationships = repository.relationships
        .filter { it.partyAIdentity == myIdentity && it.isProposed }
        .let { outgoingProposals ->
            repository.relationships.filter { relationship ->
                relationship.otherIdentity(myIdentity) != myIdentity &&
                    !(relationship.isProposed && relationship.partyBIdentity == myIdentity)
            } + outgoingProposals
        }

    if (relationships.isEmpty()) {
        Text(
            text = "No active relationships. Labels are private context — " +
                "they never grant permissions by themselves.",
            color = MacksieMuted,
        )
    } else {
        relationships.forEach { relationship ->
            val peer = relationship.otherLabel(myIdentity)
            val syncLabel = repository.syncLabelFor(myIdentity, relationship)
            val kind = syncStateKind(syncLabel)

            Card(
                colors = CardDefaults.cardColors(containerColor = MacksiePanel),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Text(
                            text = peer,
                            color = Color.White,
                            fontWeight = FontWeight.Bold,
                            modifier = Modifier.weight(1f),
                        )

                        Text(
                            text = relationship.state,
                            color = MacksieMuted,
                        )
                    }

                    SyncChip(label = syncLabel, state = kind)

                    if (relationship.isActive) {
                        Spacer(modifier = Modifier.height(8.dp))

                        Text(
                            text = "Review access to see every grant and what " +
                                "it permits. Ending the relationship is a " +
                                "separate, signed action.",
                            color = MacksieMuted,
                        )

                        Spacer(modifier = Modifier.height(10.dp))

                        Button(
                            enabled = !repository.busy,
                            modifier = Modifier.fillMaxWidth(),
                            onClick = {
                                repository.busyRun(scope, {
                                    repository.endRelationship(relationship.relationshipId)
                                }, reportStatus)
                            },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieDanger,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text("END RELATIONSHIP", fontWeight = FontWeight.Black)
                        }
                    }
                }
            }
        }
    }

    Spacer(modifier = Modifier.height(4.dp))

    Button(
        enabled = !repository.busy,
        modifier = Modifier.fillMaxWidth(),
        onClick = { showPropose = !showPropose },
        colors = ButtonDefaults.buttonColors(
            containerColor = MacksieYellow,
            contentColor = Color.Black,
        ),
    ) {
        Text(
            text = if (showPropose) "CANCEL PROPOSAL" else "PROPOSE RELATIONSHIP",
            fontWeight = FontWeight.Black,
        )
    }

    if (showPropose) {
        Spacer(modifier = Modifier.height(10.dp))

        OutlinedTextField(
            value = recipientIdentity,
            onValueChange = { recipientIdentity = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Their identity") },
            placeholder = { Text("scarlett.macksie.com") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(10.dp))

        OutlinedTextField(
            value = proposerLabel,
            onValueChange = { proposerLabel = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("What they are to you (private label)") },
            placeholder = { Text("daughter") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(10.dp))

        Button(
            enabled = !repository.busy && recipientIdentity.isNotBlank(),
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                repository.busyRun(scope, {
                    repository.proposeRelationship(recipientIdentity, proposerLabel)
                }, reportStatus)
                showPropose = false
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("SIGN & SEND PROPOSAL", fontWeight = FontWeight.Black)
        }
    }
}

// ===== Grants =====

@Composable
private fun GrantsCard(
    repository: MacksieRepository,
    myIdentity: String,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    var showIssue by remember { mutableStateOf(false) }
    var audience by remember { mutableStateOf("") }
    var capability by remember { mutableStateOf(GRANTABLE_CAPABILITIES.first()) }
    var resource by remember { mutableStateOf("") }
    var ttl by remember { mutableStateOf("") }

    val grants = repository.grants

    if (grants.isEmpty()) {
        Text(
            text = "No grants yet. A grant is one capability, one resource, " +
                "one direction — never a blanket role.",
            color = MacksieMuted,
        )
    } else {
        grants.forEach { grant ->
            val revoked = repository.isGrantLocallyRevoked(grant)
            val sentence = grant.sentence(myIdentity)

            Card(
                colors = CardDefaults.cardColors(containerColor = MacksiePanel),
                modifier = Modifier.fillMaxWidth(),
            ) {
                Column(modifier = Modifier.padding(14.dp)) {
                    Text(
                        text = if (grant.audienceIdentity == myIdentity) {
                            "Granted to you"
                        } else {
                            "Granted to ${grant.audienceIdentity}"
                        },
                        color = Color.White,
                        fontWeight = FontWeight.Bold,
                    )

                    Spacer(modifier = Modifier.height(4.dp))

                    Text(
                        text = sentence,
                        color = if (revoked) MacksieDanger else MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(4.dp))

                    Text(
                        text = grant.capability,
                        color = MacksieMuted,
                    )

                    if (revoked) {
                        Spacer(modifier = Modifier.height(4.dp))

                        Text(
                            text = "Revoked for future access. Anything already " +
                                "downloaded cannot be erased remotely.",
                            color = MacksieDanger,
                            fontWeight = FontWeight.Bold,
                        )
                    }

                    if (grant.issuerIdentity == myIdentity && !revoked) {
                        Spacer(modifier = Modifier.height(10.dp))

                        Button(
                            enabled = !repository.busy,
                            modifier = Modifier.fillMaxWidth(),
                            onClick = {
                                repository.busyRun(scope, {
                                    repository.revokeGrant(grant.grantId)
                                }, reportStatus)
                            },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieDanger,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text("REVOKE GRANT", fontWeight = FontWeight.Black)
                        }
                    }
                }
            }
        }
    }

    Spacer(modifier = Modifier.height(4.dp))

    Button(
        enabled = !repository.busy,
        modifier = Modifier.fillMaxWidth(),
        onClick = { showIssue = !showIssue },
        colors = ButtonDefaults.buttonColors(
            containerColor = MacksieYellow,
            contentColor = Color.Black,
        ),
    ) {
        Text(
            text = if (showIssue) "CANCEL GRANT" else "ISSUE GRANT",
            fontWeight = FontWeight.Black,
        )
    }

    if (showIssue) {
        Spacer(modifier = Modifier.height(10.dp))

        OutlinedTextField(
            value = audience,
            onValueChange = { audience = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("To identity") },
            placeholder = { Text("scarlett.macksie.com") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(10.dp))

        Text(
            text = "Capability",
            color = MacksieMuted,
            fontWeight = FontWeight.Bold,
        )

        Spacer(modifier = Modifier.height(4.dp))

        GRANTABLE_CAPABILITIES.forEach { candidate ->
            Row(
                modifier = Modifier
                    .fillMaxWidth()
                    .clickable { capability = candidate }
                    .padding(vertical = 6.dp),
            ) {
                Text(
                    text = if (candidate == capability) "● " else "○ ",
                    color = MacksieYellow,
                )

                Text(
                    text = capabilityDisplayName(candidate),
                    color = Color.White,
                )
            }
        }

        Spacer(modifier = Modifier.height(10.dp))

        OutlinedTextField(
            value = resource,
            onValueChange = { resource = it },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Resource scope") },
            placeholder = { Text("pic.album/family-album") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(10.dp))

        OutlinedTextField(
            value = ttl,
            onValueChange = { ttl = it.filter(Char::isDigit) },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Optional expiry (seconds, blank = until revoked)") },
            singleLine = true,
        )

        Spacer(modifier = Modifier.height(10.dp))

        Button(
            enabled = !repository.busy && audience.isNotBlank() && resource.isNotBlank(),
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                repository.busyRun(scope, {
                    repository.issueGrant(
                        audienceIdentity = audience,
                        capability = capability,
                        resourceId = resource,
                        ttlSeconds = ttl.toLongOrNull(),
                    )
                }, reportStatus)
                showIssue = false
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("SIGN & ISSUE GRANT", fontWeight = FontWeight.Black)
        }
    }
}
