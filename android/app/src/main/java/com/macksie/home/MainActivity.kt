package com.macksie.home

import android.Manifest
import android.content.ContentResolver
import android.content.ContentUris
import android.content.ContentValues
import android.content.Intent
import android.content.pm.PackageManager
import android.os.Bundle
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.core.content.ContextCompat
import androidx.compose.foundation.background
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateListOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlinx.coroutines.launch

private val MacksieYellow = Color(0xFFFFD400)
private val MacksieBackground = Color(0xFF090909)
private val MacksiePanel = Color(0xFF171717)
private val MacksieBorder = Color(0xFF303030)
private val MacksieMuted = Color(0xFFA7A7A7)

/**
 * Placeholder port advertised for nearby-device discovery. The embedded
 * Core (started by [MacksieCoreForegroundService]) doesn't expose itself
 * on the LAN by default (`lan_enabled` is off), so a discovered peer isn't
 * yet connectable through this port — only visible. Wiring discovery to
 * the embedded Core's real LAN-facing port is separate follow-on work.
 */
private const val NEARBY_PLACEHOLDER_PORT = 47332

/** Where this phone's own embedded Core listens — see [MacksieCoreForegroundService]. */
private const val EMBEDDED_CORE_URL = "http://127.0.0.1:7331"

/**
 * Most-recent photos backed up per tap of "BACKUP PHOTOS". Camera backup and
 * a single manual file pick both end up calling the same
 * [MacksieClient.uploadFile] — this is just a different, larger source of
 * bytes, not a separate upload path. Kept small so one tap stays fast and
 * bounded rather than silently uploading an entire camera roll.
 */
private const val CAMERA_BACKUP_LIMIT = 12

class MainActivity : ComponentActivity() {
    private val notificationPermissionLauncher = registerForActivityResult(
        ActivityResultContracts.RequestPermission(),
    ) { /* Foreground service runs either way; only the notification's visibility depends on this. */ }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        notificationPermissionLauncher.launch(Manifest.permission.POST_NOTIFICATIONS)

        startForegroundService(Intent(this, MacksieCoreForegroundService::class.java))

        val deviceIdentity = DeviceIdentity(applicationContext)

        setContent {
            MacksieTheme {
                MacksieScreen(deviceIdentity)
            }
        }
    }
}

@Composable
private fun MacksieTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = MacksieYellow,
            onPrimary = Color.Black,
            background = MacksieBackground,
            onBackground = Color.White,
            surface = MacksiePanel,
            onSurface = Color.White,
        ),
        content = content,
    )
}

@Composable
private fun MacksieScreen(device: DeviceIdentity) {
    val context = LocalContext.current

    val preferences = context.getSharedPreferences(
        "macksie_android_settings",
        android.content.Context.MODE_PRIVATE,
    )

    var coreUrl by remember {
        mutableStateOf(
            preferences.getString("core_url", EMBEDDED_CORE_URL).orEmpty(),
        )
    }

    var pairingCode by remember {
        mutableStateOf("")
    }

    var message by remember {
        mutableStateOf(
            "Hello from the first native Macksie Android app.",
        )
    }

    var targetIdentity by remember {
        mutableStateOf("")
    }

    var federatedMessage by remember {
        mutableStateOf("")
    }

    var coreInfo by remember {
        mutableStateOf<CoreInfo?>(null)
    }

    var status by remember {
        mutableStateOf(
            device.pairedIdentity?.let {
                "Previously paired with $it"
            } ?: "Enter the phone URL shown by Macksie Core.",
        )
    }

    var busy by remember {
        mutableStateOf(false)
    }

    var showMore by remember {
        mutableStateOf(false)
    }

    var vaultFiles by remember {
        mutableStateOf<List<VaultFile>>(emptyList())
    }

    var vaultStatus by remember {
        mutableStateOf("")
    }

    var privateAlbum by remember {
        mutableStateOf<PrivateAlbum?>(null)
    }

    var feedMessages by remember {
        mutableStateOf<List<StoredMessage>>(emptyList())
    }

    val scope = rememberCoroutineScope()

    val nearbyPeers = remember {
        mutableStateListOf<NearbyPeer>()
    }

    DisposableEffect(Unit) {
        val discovery = NearbyDiscovery(context)

        discovery.startAdvertising(
            identity = device.deviceName,
            port = NEARBY_PLACEHOLDER_PORT,
        )

        discovery.startDiscovery(
            onPeerFound = { peer ->
                val existingIndex = nearbyPeers.indexOfFirst { found ->
                    found.identity == peer.identity && found.host == peer.host
                }

                if (existingIndex >= 0) {
                    nearbyPeers[existingIndex] = peer
                } else {
                    nearbyPeers.add(peer)
                }
            },
            onPeerLost = { serviceName ->
                nearbyPeers.removeAll { peer -> peer.identity == serviceName }
            },
        )

        onDispose {
            discovery.stopAdvertising()
            discovery.stopDiscovery()
        }
    }

    fun perform(
        workingMessage: String,
        action: suspend () -> String,
    ) {
        scope.launch {
            busy = true
            status = workingMessage

            status = try {
                action()
            } catch (error: Exception) {
                "Error: ${error.message ?: "Unknown error"}"
            } finally {
                busy = false
            }
        }
    }

    fun refreshVaultAndFeed() {
        if (coreUrl.isBlank()) return

        val client = MacksieClient(coreUrl, device)

        scope.launch {
            runCatching { client.listFiles() }
                .onSuccess { files -> vaultFiles = files }

            runCatching { client.listMessages() }
                .onSuccess { messages -> feedMessages = messages }
        }
    }

    fun queryFileName(uri: android.net.Uri): String {
        context.contentResolver.query(uri, null, null, null, null)?.use { cursor ->
            val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)

            if (nameIndex >= 0 && cursor.moveToFirst()) {
                return cursor.getString(nameIndex)
            }
        }

        return "file"
    }

    val filePickerLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri ->
        if (uri == null) return@rememberLauncherForActivityResult

        scope.launch {
            vaultStatus = "Uploading…"

            vaultStatus = try {
                val resolver = context.contentResolver
                val bytes = resolver.openInputStream(uri)?.use { stream -> stream.readBytes() }
                    ?: error("Could not read the selected file")
                val fileName = queryFileName(uri)
                val contentType = resolver.getType(uri) ?: "application/octet-stream"

                MacksieClient(coreUrl, device).uploadFile(fileName, contentType, bytes)

                refreshVaultAndFeed()
                ""
            } catch (error: Exception) {
                "Upload failed: ${error.message ?: "Unknown error"}"
            }
        }
    }

    fun downloadVaultFile(file: VaultFile) {
        scope.launch {
            vaultStatus = "Downloading ${file.fileName}…"

            vaultStatus = try {
                val (metadata, bytes) = MacksieClient(coreUrl, device).downloadFile(file.fileId)

                val values = ContentValues().apply {
                    put(MediaStore.Downloads.DISPLAY_NAME, metadata.fileName)
                    put(MediaStore.Downloads.MIME_TYPE, metadata.contentType)
                    put(MediaStore.Downloads.IS_PENDING, 1)
                }

                val resolver = context.contentResolver
                val itemUri = resolver.insert(MediaStore.Downloads.EXTERNAL_CONTENT_URI, values)
                    ?: error("Could not create a Downloads entry")

                resolver.openOutputStream(itemUri)?.use { stream -> stream.write(bytes) }

                values.clear()
                values.put(MediaStore.Downloads.IS_PENDING, 0)
                resolver.update(itemUri, values, null, null)

                "Saved ${metadata.fileName} to Downloads"
            } catch (error: Exception) {
                "Download failed: ${error.message ?: "Unknown error"}"
            }
        }
    }

    /**
     * Backs up the most recent photos from this device's camera roll into
     * this identity's Vault, tagged private — personal backup, not a public
     * Portrait post. Reuses [MacksieClient.uploadFile] exactly as the manual
     * file picker does; the only difference is where the bytes come from.
     */
    fun backupCameraPhotos() {
        scope.launch {
            vaultStatus = "Finding recent photos…"

            vaultStatus = try {
                val resolver = context.contentResolver
                val projection = arrayOf(
                    MediaStore.Images.Media._ID,
                    MediaStore.Images.Media.DISPLAY_NAME,
                )

                val queryArgs = Bundle().apply {
                    putStringArray(
                        ContentResolver.QUERY_ARG_SORT_COLUMNS,
                        arrayOf(MediaStore.Images.Media.DATE_ADDED),
                    )
                    putInt(
                        ContentResolver.QUERY_ARG_SORT_DIRECTION,
                        ContentResolver.QUERY_SORT_DIRECTION_DESCENDING,
                    )
                    putInt(ContentResolver.QUERY_ARG_LIMIT, CAMERA_BACKUP_LIMIT)
                }

                val photos = mutableListOf<Pair<android.net.Uri, String>>()

                resolver.query(
                    MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                    projection,
                    queryArgs,
                    null,
                )?.use { cursor ->
                    val idColumn = cursor.getColumnIndexOrThrow(MediaStore.Images.Media._ID)
                    val nameColumn = cursor.getColumnIndexOrThrow(
                        MediaStore.Images.Media.DISPLAY_NAME,
                    )

                    while (cursor.moveToNext()) {
                        val id = cursor.getLong(idColumn)
                        val name = cursor.getString(nameColumn) ?: "photo_$id.jpg"
                        val uri = ContentUris.withAppendedId(
                            MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                            id,
                        )

                        photos.add(uri to name)
                    }
                }

                if (photos.isEmpty()) {
                    "No photos found to back up"
                } else {
                    var uploaded = 0
                    var skipped = 0

                    for ((index, entry) in photos.withIndex()) {
                        val (uri, name) = entry
                        vaultStatus = "Backing up photo ${index + 1} of ${photos.size}…"

                        // One bad photo (a duplicate MediaStore row for the same
                        // shot is common) shouldn't abort the rest of the batch.
                        runCatching {
                            val bytes = resolver.openInputStream(uri)?.use { stream ->
                                stream.readBytes()
                            }
                            val contentType = resolver.getType(uri) ?: "image/jpeg"

                            require(bytes != null && bytes.isNotEmpty()) {
                                "Could not read photo"
                            }

                            MacksieClient(coreUrl, device).uploadFile(
                                fileName = name,
                                contentType = contentType,
                                bytes = bytes,
                                visibility = "private",
                            )
                        }.onSuccess {
                            uploaded += 1
                        }.onFailure {
                            skipped += 1
                        }
                    }

                    refreshVaultAndFeed()

                    if (skipped == 0) {
                        "Backed up $uploaded photo(s) to your private Vault"
                    } else {
                        "Backed up $uploaded photo(s), skipped $skipped " +
                            "(already backed up or unreadable)"
                    }
                }
            } catch (error: Exception) {
                "Photo backup failed: ${error.message ?: "Unknown error"}"
            }
        }
    }

    val photoPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted -> if (granted) backupCameraPhotos() }

    fun requestCameraBackup() {
        val granted = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.READ_MEDIA_IMAGES,
        ) == PackageManager.PERMISSION_GRANTED

        if (granted) {
            backupCameraPhotos()
        } else {
            photoPermissionLauncher.launch(Manifest.permission.READ_MEDIA_IMAGES)
        }
    }

    Surface(
        modifier = Modifier.fillMaxSize(),
        color = MacksieBackground,
    ) {
        Column(
            modifier = Modifier
                .fillMaxSize()
                .verticalScroll(rememberScrollState())
                .padding(20.dp),
            verticalArrangement = Arrangement.spacedBy(16.dp),
        ) {
            Spacer(modifier = Modifier.height(12.dp))

            Text(
                text = "MACKSIE.",
                color = Color.White,
                fontSize = 44.sp,
                fontWeight = FontWeight.Black,
            )

            Text(
                text = "Macksie connects your devices directly to each " +
                    "other — no server, no internet required.",
                color = MacksieMuted,
            )

            MacksieCard(title = null) {
                Text(
                    text = status,
                    color = MacksieYellow,
                    fontWeight = FontWeight.Bold,
                )

                if (nearbyPeers.isNotEmpty()) {
                    Spacer(modifier = Modifier.height(16.dp))

                    Text(
                        text = "NEARBY, NO INTERNET NEEDED",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(4.dp))

                    nearbyPeers.forEach { peer ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable {
                                    coreUrl = "http://${peer.host}:${peer.port}"
                                }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                text = peer.identity,
                                color = Color.White,
                                modifier = Modifier.weight(1f),
                            )

                            Text(
                                text = "${peer.host}:${peer.port}",
                                color = MacksieMuted,
                            )
                        }
                    }
                }

                Spacer(modifier = Modifier.height(16.dp))

                OutlinedTextField(
                    value = coreUrl,
                    onValueChange = { value ->
                        coreUrl = value
                    },
                    modifier = Modifier.fillMaxWidth(),
                    label = {
                        Text("Phone gateway URL")
                    },
                    placeholder = {
                        Text("http://192.168.1.50:7332")
                    },
                    singleLine = true,
                )

                Spacer(modifier = Modifier.height(12.dp))

                Button(
                    enabled = !busy && coreUrl.isNotBlank(),
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        preferences.edit()
                            .putString(
                                "core_url",
                                coreUrl.trim().trimEnd('/'),
                            )
                            .apply()

                        perform("Connecting to Macksie Core…") {
                            val info = MacksieClient(
                                coreUrl,
                                device,
                            ).connect()

                            coreInfo = info
                            refreshVaultAndFeed()

                            "Connected to ${info.identity}"
                        }
                    },
                    colors = ButtonDefaults.buttonColors(
                        containerColor = MacksieYellow,
                        contentColor = Color.Black,
                    ),
                ) {
                    Text(
                        text = "CONNECT",
                        fontWeight = FontWeight.Black,
                    )
                }

                coreInfo?.let { info ->
                    Spacer(modifier = Modifier.height(16.dp))

                    Detail("Identity", info.identity)
                    Detail("Name", info.displayName)
                    Detail(
                        "Core device",
                        "${info.deviceName} · ${info.deviceType}",
                    )
                    Detail("Core version", info.version)

                    Spacer(modifier = Modifier.height(12.dp))

                    Button(
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            context.startActivity(
                                Intent(context, IptvActivity::class.java)
                                    .putExtra(
                                        IptvActivity.EXTRA_CORE_URL,
                                        coreUrl.trim().trimEnd('/'),
                                    ),
                            )
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieYellow,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text(
                            text = "OPEN IPTV",
                            fontWeight = FontWeight.Black,
                        )
                    }
                }

                Spacer(modifier = Modifier.height(16.dp))

                Text(
                    text = if (showMore) "Hide advanced ▲" else "Show advanced ▼",
                    color = MacksieMuted,
                    fontWeight = FontWeight.Bold,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { showMore = !showMore }
                        .padding(vertical = 4.dp),
                )

                if (showMore) {
                    Spacer(modifier = Modifier.height(12.dp))
                    SectionDivider()

                    Text(
                        text = "PAIR THIS PHONE",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "Start pairing from the private desktop dashboard, then enter its six-digit code here.",
                        color = MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    OutlinedTextField(
                        value = pairingCode,
                        onValueChange = { value ->
                            pairingCode = value
                                .filter(Char::isDigit)
                                .take(6)
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = {
                            Text("Six-digit pairing code")
                        },
                        keyboardOptions = KeyboardOptions(
                            keyboardType = KeyboardType.Number,
                        ),
                        singleLine = true,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Button(
                        enabled = (
                            !busy &&
                                coreUrl.isNotBlank() &&
                                pairingCode.length == 6
                            ),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            perform("Verifying this phone…") {
                                val trusted = MacksieClient(
                                    coreUrl,
                                    device,
                                ).pair(pairingCode)

                                pairingCode = ""

                                "${trusted.deviceName} is now trusted by ${trusted.identity}"
                            }
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieYellow,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text(
                            text = "PAIR PHONE",
                            fontWeight = FontWeight.Black,
                        )
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "KIN PRIVATE ALBUM",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "The Linux Core must grant this exact phone access. The request is signed and checked by Kin.",
                        color = MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Button(
                        enabled = !busy && coreUrl.isNotBlank(),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            perform("Asking Kin for private album access…") {
                                val album = MacksieClient(
                                    coreUrl,
                                    device,
                                ).readPrivateTestAlbum()
                                privateAlbum = album
                                "Kin authorized ${album.title}"
                            }
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieYellow,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text(
                            text = "OPEN KIN TEST ALBUM",
                            fontWeight = FontWeight.Black,
                        )
                    }

                    privateAlbum?.let { album ->
                        Spacer(modifier = Modifier.height(10.dp))
                        Card(
                            colors = CardDefaults.cardColors(
                                containerColor = MacksiePanel,
                            ),
                            modifier = Modifier.fillMaxWidth(),
                        ) {
                            Column(modifier = Modifier.padding(12.dp)) {
                                Text(
                                    text = album.title,
                                    color = Color.White,
                                    fontWeight = FontWeight.Bold,
                                )
                                Text(
                                    text = "${album.ownerIdentity} · ${album.albumId}",
                                    color = MacksieMuted,
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "VAULT",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "Files stored on this Core, reachable from your paired devices.",
                        color = MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            enabled = !busy && coreUrl.isNotBlank(),
                            modifier = Modifier.weight(1f),
                            onClick = { filePickerLauncher.launch("*/*") },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieYellow,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text(
                                text = "UPLOAD FILE",
                                fontWeight = FontWeight.Black,
                            )
                        }

                        Button(
                            enabled = !busy && coreUrl.isNotBlank(),
                            modifier = Modifier.weight(1f),
                            onClick = { requestCameraBackup() },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieYellow,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text(
                                text = "BACKUP PHOTOS",
                                fontWeight = FontWeight.Black,
                            )
                        }
                    }

                    if (vaultStatus.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(8.dp))

                        Text(
                            text = vaultStatus,
                            color = MacksieMuted,
                        )
                    }

                    if (vaultFiles.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(12.dp))

                        vaultFiles.forEach { file ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .clickable { downloadVaultFile(file) }
                                    .padding(vertical = 8.dp),
                            ) {
                                Text(
                                    text = file.fileName,
                                    color = Color.White,
                                    modifier = Modifier.weight(1f),
                                )

                                Text(
                                    text = "${file.sizeBytes / 1024} KB · ${file.visibility}",
                                    color = MacksieMuted,
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "SEND A SIGNED MESSAGE",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    OutlinedTextField(
                        value = message,
                        onValueChange = { value ->
                            message = value
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = {
                            Text("Message")
                        },
                        minLines = 3,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Button(
                        enabled = (
                            !busy &&
                                coreUrl.isNotBlank() &&
                                message.isNotBlank()
                            ),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            perform("Signing and sending message…") {
                                val stored = MacksieClient(
                                    coreUrl,
                                    device,
                                ).sendMessage(message)

                                refreshVaultAndFeed()

                                "Signed message accepted: ${stored.messageId.take(8)}"
                            }
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieYellow,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text(
                            text = "SEND SIGNED MESSAGE",
                            fontWeight = FontWeight.Black,
                        )
                    }

                    if (feedMessages.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(16.dp))

                        Text(
                            text = "YOUR FEED",
                            color = MacksieYellow,
                            fontWeight = FontWeight.Black,
                        )

                        Spacer(modifier = Modifier.height(4.dp))

                        feedMessages.reversed().forEach { post ->
                            Row(
                                modifier = Modifier
                                    .fillMaxWidth()
                                    .padding(vertical = 8.dp),
                            ) {
                                Text(
                                    text = post.body,
                                    color = Color.White,
                                )
                            }
                        }
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "SEND TO ANOTHER IDENTITY",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "Ask this phone's Core to relay a message to someone else's Macksie identity, through the directory.",
                        color = MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    OutlinedTextField(
                        value = targetIdentity,
                        onValueChange = { value ->
                            targetIdentity = value
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = {
                            Text("Their identity")
                        },
                        placeholder = {
                            Text("scarlett.macksie.com")
                        },
                        singleLine = true,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    OutlinedTextField(
                        value = federatedMessage,
                        onValueChange = { value ->
                            federatedMessage = value
                        },
                        modifier = Modifier.fillMaxWidth(),
                        label = {
                            Text("Message")
                        },
                        minLines = 3,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Button(
                        enabled = (
                            !busy &&
                                coreUrl.isNotBlank() &&
                                targetIdentity.isNotBlank() &&
                                federatedMessage.isNotBlank()
                            ),
                        modifier = Modifier.fillMaxWidth(),
                        onClick = {
                            perform("Relaying message through the directory…") {
                                val sentTo = MacksieClient(
                                    coreUrl,
                                    device,
                                ).sendFederatedMessage(
                                    targetIdentity,
                                    federatedMessage,
                                )

                                "Message relayed to $sentTo"
                            }
                        },
                        colors = ButtonDefaults.buttonColors(
                            containerColor = MacksieYellow,
                            contentColor = Color.Black,
                        ),
                    ) {
                        Text(
                            text = "SEND ACROSS MACKSIE",
                            fontWeight = FontWeight.Black,
                        )
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "VAULT",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Text(
                        text = "Files stay on your Core. This trusted device signs every transfer request.",
                        color = MacksieMuted,
                    )

                    Spacer(modifier = Modifier.height(12.dp))

                    Row(
                        modifier = Modifier.fillMaxWidth(),
                        horizontalArrangement = Arrangement.spacedBy(8.dp),
                    ) {
                        Button(
                            enabled = !busy && coreUrl.isNotBlank(),
                            modifier = Modifier.weight(1f),
                            onClick = { refreshVaultAndFeed() },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieYellow,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text("REFRESH", fontWeight = FontWeight.Black)
                        }

                        Button(
                            enabled = !busy && coreUrl.isNotBlank(),
                            modifier = Modifier.weight(1f),
                            onClick = { filePickerLauncher.launch("*/*") },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieYellow,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text("UPLOAD", fontWeight = FontWeight.Black)
                        }

                        Button(
                            enabled = !busy && coreUrl.isNotBlank(),
                            modifier = Modifier.weight(1f),
                            onClick = { requestCameraBackup() },
                            colors = ButtonDefaults.buttonColors(
                                containerColor = MacksieYellow,
                                contentColor = Color.Black,
                            ),
                        ) {
                            Text("PHOTOS", fontWeight = FontWeight.Black)
                        }
                    }

                    if (vaultStatus.isNotBlank()) {
                        Spacer(modifier = Modifier.height(8.dp))
                        Text(vaultStatus, color = MacksieMuted)
                    }

                    vaultFiles.forEach { file ->
                        Row(
                            modifier = Modifier
                                .fillMaxWidth()
                                .clickable { downloadVaultFile(file) }
                                .padding(vertical = 8.dp),
                        ) {
                            Text(
                                text = file.fileName,
                                color = Color.White,
                                modifier = Modifier.weight(1f),
                            )
                            Text(
                                text = "${file.sizeBytes / 1024} KB · ${file.visibility} ↓",
                                color = MacksieMuted,
                            )
                        }
                    }

                    if (feedMessages.isNotEmpty()) {
                        Spacer(modifier = Modifier.height(16.dp))
                        Text(
                            text = "THIS DEVICE'S FEED",
                            color = MacksieYellow,
                            fontWeight = FontWeight.Black,
                        )
                        feedMessages.takeLast(5).reversed().forEach { stored ->
                            Text(
                                text = stored.body,
                                color = Color.White,
                                modifier = Modifier.padding(vertical = 6.dp),
                            )
                        }
                    }

                    Spacer(modifier = Modifier.height(16.dp))
                    SectionDivider()

                    Text(
                        text = "THIS ANDROID DEVICE",
                        color = MacksieYellow,
                        fontWeight = FontWeight.Black,
                    )

                    Spacer(modifier = Modifier.height(8.dp))

                    Detail("Name", device.deviceName)
                    Detail("Type", device.deviceType)
                    Detail("Device ID", device.deviceId)
                    Detail(
                        "Public key",
                        device.publicKeyBase64(),
                    )
                }
            }

            Text(
                text = "Macksie Android 0.0.1",
                color = MacksieMuted,
                modifier = Modifier.padding(
                    top = 8.dp,
                    bottom = 36.dp,
                ),
            )
        }
    }
}

@Composable
private fun MacksieCard(
    title: String?,
    content: @Composable () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(
            containerColor = MacksiePanel,
        ),
        border = androidx.compose.foundation.BorderStroke(
            width = 1.dp,
            color = MacksieBorder,
        ),
    ) {
        Column(
            modifier = Modifier.padding(20.dp),
        ) {
            if (title != null) {
                Text(
                    text = title,
                    color = MacksieYellow,
                    fontWeight = FontWeight.Black,
                )

                Spacer(modifier = Modifier.height(14.dp))
            }

            content()
        }
    }
}

@Composable
private fun SectionDivider() {
    Spacer(
        modifier = Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MacksieBorder),
    )
    Spacer(modifier = Modifier.height(16.dp))
}

@Composable
private fun Detail(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 5.dp),
    ) {
        Text(
            text = label,
            color = MacksieMuted,
            modifier = Modifier.weight(0.34f),
        )

        Text(
            text = value,
            color = Color.White,
            modifier = Modifier.weight(0.66f),
        )
    }
}
