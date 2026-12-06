package com.macksie.home

import android.Manifest
import android.content.ContentResolver
import android.content.ContentUris
import android.content.ContentValues
import android.content.Context
import android.content.pm.PackageManager
import android.net.Uri
import android.provider.MediaStore
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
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
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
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
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.core.content.ContextCompat
import kotlinx.coroutines.launch

private const val CAMERA_BACKUP_LIMIT = 12

/**
 * Portrait — Kin-gated albums and encrypted photo backup. Reads go through
 * the Pic routes; photo bytes go through the Vault routes, private by
 * default. The grant receipt is the plain-language permission sentence Core
 * returned, never a guessed "you can read this".
 */
@Composable
fun PortraitScreen(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val context = LocalContext.current
    val scope = rememberCoroutineScope()

    var albumStatus by remember { mutableStateOf("") }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(20.dp),
        verticalArrangement = Arrangement.spacedBy(16.dp),
    ) {
        Spacer(modifier = Modifier.height(12.dp))

        SectionHeader("PRIVATE ALBUMS")

        GeneralAlbumsCard(repository, reportStatus)

        SectionHeader("INTEROPERABILITY LAB")

        AlbumCard(repository, reportStatus, albumStatus) { status ->
            albumStatus = status
        }

        SectionHeader("PHOTO BACKUP (PRIVATE VAULT)")

        VaultPhotoCard(repository, context, reportStatus)
    }
}

@Composable
private fun GeneralAlbumsCard(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    var title by remember { mutableStateOf("") }
    var selectedFileIds by remember { mutableStateOf<Set<String>>(emptySet()) }
    var selectedAlbumId by remember { mutableStateOf("") }
    var selectedAudience by remember { mutableStateOf("") }
    val myIdentity = repository.coreInfo?.identity.orEmpty()
    val privateImages = repository.vaultFiles.filter {
        it.visibility == "private" && it.contentType.startsWith("image/")
    }
    val activeRelationships = repository.relationships.filter { it.isActive }

    MacksieCard(title = "OWNER-CONTROLLED CATALOG") {
        Text(
            text = "An album names explicit private Vault images. Creating it " +
                "does not share it; access requires a separate exact Kin grant.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        OutlinedTextField(
            value = title,
            onValueChange = { title = it.take(256) },
            modifier = Modifier.fillMaxWidth(),
            label = { Text("Album title") },
            singleLine = true,
        )

        if (privateImages.isEmpty()) {
            Text(
                text = "Upload a private image to Vault before creating an album.",
                color = MacksieMuted,
                modifier = Modifier.padding(vertical = 10.dp),
            )
        } else {
            privateImages.forEach { file ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable {
                            selectedFileIds = if (file.fileId in selectedFileIds) {
                                selectedFileIds - file.fileId
                            } else {
                                selectedFileIds + file.fileId
                            }
                        }
                        .padding(vertical = 3.dp),
                ) {
                    Checkbox(
                        checked = file.fileId in selectedFileIds,
                        onCheckedChange = { checked ->
                            selectedFileIds = if (checked) {
                                selectedFileIds + file.fileId
                            } else {
                                selectedFileIds - file.fileId
                            }
                        },
                    )
                    Text(file.fileName, color = Color.White, modifier = Modifier.padding(top = 12.dp))
                }
            }
        }

        Button(
            enabled = !repository.busy && title.isNotBlank() && selectedFileIds.isNotEmpty(),
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                repository.busyRun(scope, {
                    repository.createPrivateAlbum(title, selectedFileIds.toList())
                }, { result ->
                    if (!result.startsWith("Error:")) {
                        title = ""
                        selectedFileIds = emptySet()
                    }
                    reportStatus(result)
                })
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("CREATE PRIVATE ALBUM", fontWeight = FontWeight.Black)
        }

        repository.privateAlbums.forEach { album ->
            Spacer(modifier = Modifier.height(10.dp))
            Text(album.title, color = Color.White, fontWeight = FontWeight.Bold)
            Text(
                text = "${album.fileIds.size} image reference(s) · pic.album/${album.albumId}",
                color = MacksieMuted,
                fontSize = 11.sp,
            )
        }

        if (repository.privateAlbums.isNotEmpty()) {
            Spacer(modifier = Modifier.height(16.dp))
            Text("EXACT READ GRANT", color = MacksieYellow, fontWeight = FontWeight.Black)

            repository.privateAlbums.forEach { album ->
                Text(
                    text = if (selectedAlbumId == album.albumId) "● ${album.title}" else "○ ${album.title}",
                    color = if (selectedAlbumId == album.albumId) MacksieYellow else MacksieMuted,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { selectedAlbumId = album.albumId }
                        .padding(vertical = 6.dp),
                )
            }
            activeRelationships.forEach { relationship ->
                val identity = relationship.otherIdentity(myIdentity)
                Text(
                    text = if (selectedAudience == identity) "● $identity" else "○ $identity",
                    color = if (selectedAudience == identity) MacksieYellow else MacksieMuted,
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { selectedAudience = identity }
                        .padding(vertical = 6.dp),
                )
            }

            Button(
                enabled = !repository.busy && selectedAlbumId.isNotBlank() && selectedAudience.isNotBlank(),
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    val album = repository.privateAlbums.first { it.albumId == selectedAlbumId }
                    repository.busyRun(scope, {
                        repository.grantPrivateAlbum(album, selectedAudience)
                    }, reportStatus)
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("ISSUE SIGNED ALBUM GRANT", fontWeight = FontWeight.Black)
            }
        }

        val albumGrants = repository.grants.filter {
            it.capability == "PicAlbumRead" && it.resourceId.startsWith("pic.album/")
        }
        albumGrants.forEach { grant ->
            Spacer(modifier = Modifier.height(10.dp))
            Text(grant.sentence(myIdentity), color = Color.White)
            Text(
                text = if (repository.isGrantLocallyRevoked(grant)) {
                    "Revoked for future access. Previously received copies cannot be erased remotely."
                } else {
                    "Future reads allowed by this exact grant."
                },
                color = if (repository.isGrantLocallyRevoked(grant)) MacksieDanger else MacksieGood,
                fontSize = 11.sp,
            )
            if (!repository.isGrantLocallyRevoked(grant) && grant.issuerIdentity == myIdentity) {
                Button(
                    enabled = !repository.busy,
                    modifier = Modifier.fillMaxWidth(),
                    onClick = {
                        repository.busyRun(scope, { repository.revokeGrant(grant.grantId) }, reportStatus)
                    },
                ) {
                    Text("REVOKE FUTURE ACCESS")
                }
            }
        }
    }
}

@Composable
private fun AlbumCard(
    repository: MacksieRepository,
    reportStatus: (String) -> Unit,
    albumStatus: String,
    setAlbumStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()
    val myIdentity = repository.coreInfo?.identity ?: ""
    val album = repository.album

    MacksieCard(title = "PRIVATE ALBUM") {
        Text(
            text = "Pic lets you read exactly the albums Kin grants you — " +
                "nothing else. Access is capability-, resource- and " +
                "device-scoped.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        val grant = repository.grants.lastOrNull {
            it.capability == "PicAlbumRead" && it.audienceIdentity == myIdentity
        }

        if (repository.usingEmbeddedCore) {
            Text(
                text = "Owner view on this phone's embedded Core. A Kin grant " +
                    "is required only when another identity or device reads it.",
                color = MacksieMuted,
            )
        } else if (grant != null) {
            Text(
                text = "GRANT RECEIPT",
                color = MacksieGood,
                fontWeight = FontWeight.Black,
            )

            Spacer(modifier = Modifier.height(6.dp))

            Text(
                text = grant.sentence(myIdentity),
                color = Color.White,
            )

            if (repository.isGrantLocallyRevoked(grant)) {
                Spacer(modifier = Modifier.height(6.dp))

                Text(
                    text = "This grant is revoked for future access.",
                    color = MacksieDanger,
                    fontWeight = FontWeight.Bold,
                )
            }
        } else {
            Text(
                text = "No pic.album.read grant on this Core yet. Request " +
                    "one for the test album — the request is signed and " +
                    "checked by Kin.",
                color = MacksieMuted,
            )

            Spacer(modifier = Modifier.height(12.dp))

            Button(
                enabled = !repository.busy,
                modifier = Modifier.fillMaxWidth(),
                onClick = {
                    repository.busyRun(scope, {
                        repository.grantTestAlbumAccess()
                    }, reportStatus)
                },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("REQUEST TEST ALBUM ACCESS", fontWeight = FontWeight.Black)
            }
        }

        Spacer(modifier = Modifier.height(14.dp))

        Button(
            enabled = !repository.busy,
            modifier = Modifier.fillMaxWidth(),
            onClick = {
                repository.busyRun(scope, {
                    val client = repository.client()
                    val result = client.readPrivateTestAlbum()
                    repository.refreshAll()
                    "Kin authorized ${result.title} ($result.ownerIdentity)"
                }, setAlbumStatus)
            },
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
        ) {
            Text("READ ALBUM", fontWeight = FontWeight.Black)
        }

        album?.let { album ->
            Spacer(modifier = Modifier.height(10.dp))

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

        if (albumStatus.isNotBlank()) {
            Spacer(modifier = Modifier.height(8.dp))
            Text(text = albumStatus, color = MacksieWarn)
        }
    }
}

@Composable
private fun VaultPhotoCard(
    repository: MacksieRepository,
    context: Context,
    reportStatus: (String) -> Unit,
) {
    val scope = rememberCoroutineScope()

    var vaultStatus by remember { mutableStateOf("") }

    val filePicker = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.GetContent(),
    ) { uri: Uri? ->
        if (uri == null) return@rememberLauncherForActivityResult

        scope.launch {
            vaultStatus = "Uploading…"

            vaultStatus = runCatching {
                val resolver = context.contentResolver
                val bytes = resolver.openInputStream(uri)?.use { stream ->
                    stream.readBytes()
                } ?: error("Could not read the selected file")

                val name = queryFileName(resolver, uri)
                val contentType = resolver.getType(uri) ?: "application/octet-stream"

                repository.uploadVaultFile(name, contentType, bytes)
            }.getOrElse {
                "Upload failed: ${it.message ?: "Unknown error"}"
            }
        }
    }

    val photoPermissionLauncher = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.RequestPermission(),
    ) { granted ->
        if (granted) {
            backupCameraPhotos(repository, context, scope) { status ->
                vaultStatus = status
            }
        } else {
            vaultStatus = "Photo permission was not granted"
        }
    }

    fun requestCameraBackup() {
        val granted = ContextCompat.checkSelfPermission(
            context,
            Manifest.permission.READ_MEDIA_IMAGES,
        ) == PackageManager.PERMISSION_GRANTED

        if (granted) {
            backupCameraPhotos(repository, context, scope) { status ->
                vaultStatus = status
            }
        } else {
            photoPermissionLauncher.launch(Manifest.permission.READ_MEDIA_IMAGES)
        }
    }

    fun downloadPhoto(file: VaultFile) {
        scope.launch {
            vaultStatus = "Downloading ${file.fileName}…"

            vaultStatus = runCatching {
                val (metadata, bytes) = repository.client().downloadFile(file.fileId)

                val values = ContentValues().apply {
                    put(MediaStore.Images.Media.DISPLAY_NAME, metadata.fileName)
                    put(MediaStore.Images.Media.MIME_TYPE, metadata.contentType)
                    put(MediaStore.Images.Media.IS_PENDING, 1)
                }

                val resolver = context.contentResolver
                val itemUri = resolver.insert(
                    MediaStore.Images.Media.EXTERNAL_CONTENT_URI,
                    values,
                ) ?: error("Could not create a gallery entry")

                resolver.openOutputStream(itemUri)?.use { stream ->
                    stream.write(bytes)
                }

                values.clear()
                values.put(MediaStore.Images.Media.IS_PENDING, 0)
                resolver.update(itemUri, values, null, null)

                "Saved ${metadata.fileName} to the gallery"
            }.getOrElse {
                "Download failed: ${it.message ?: "Unknown error"}"
            }
        }
    }

    MacksieCard(title = "VAULT") {
        Text(
            text = "Photos are private Vault objects on this identity's " +
                "trusted devices. The embedded Core path stays on this " +
                "phone; remote Core transport still requires the pending " +
                "TLS milestone.",
            color = MacksieMuted,
        )

        Spacer(modifier = Modifier.height(12.dp))

        Row(
            modifier = Modifier.fillMaxWidth(),
            horizontalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Button(
                enabled = !repository.busy,
                modifier = Modifier.weight(1f),
                onClick = { filePicker.launch("image/*") },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("PICK PHOTO", fontWeight = FontWeight.Black)
            }

            Button(
                enabled = !repository.busy,
                modifier = Modifier.weight(1f),
                onClick = { requestCameraBackup() },
                colors = ButtonDefaults.buttonColors(
                    containerColor = MacksieYellow,
                    contentColor = Color.Black,
                ),
            ) {
                Text("BACKUP CAMERA", fontWeight = FontWeight.Black)
            }
        }

        if (vaultStatus.isNotBlank()) {
            Spacer(modifier = Modifier.height(8.dp))
            Text(text = vaultStatus, color = MacksieWarn)
        }

        val files = repository.vaultFiles

        if (files.isNotEmpty()) {
            Spacer(modifier = Modifier.height(12.dp))

            Text(
                text = "PRIVATE VAULT FILES",
                color = MacksieYellow,
                fontWeight = FontWeight.Black,
            )

            files.forEach { file ->
                Row(
                    modifier = Modifier
                        .fillMaxWidth()
                        .clickable { downloadPhoto(file) }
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
    }
}

/** Backs up the most recent photos to this identity's private Vault. */
private fun backupCameraPhotos(
    repository: MacksieRepository,
    context: Context,
    scope: kotlinx.coroutines.CoroutineScope,
    onStatus: (String) -> Unit,
) {
    scope.launch {
        onStatus("Finding recent photos…")

        onStatus(runCatching {
            val resolver = context.contentResolver
            val projection = arrayOf(
                MediaStore.Images.Media._ID,
                MediaStore.Images.Media.DISPLAY_NAME,
            )

            val queryArgs = android.os.Bundle().apply {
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

            val photos = mutableListOf<Pair<Uri, String>>()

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

                    onStatus("Backing up photo ${index + 1} of ${photos.size}…")

                    runCatching {
                        val bytes = resolver.openInputStream(uri)?.use { stream ->
                            stream.readBytes()
                        }
                        val contentType = resolver.getType(uri) ?: "image/jpeg"

                        require(bytes != null && bytes.isNotEmpty()) {
                            "Could not read photo"
                        }

                        repository.uploadVaultFile(
                            fileName = name,
                            contentType = contentType,
                            bytes = bytes,
                        )
                    }.onSuccess {
                        uploaded += 1
                    }.onFailure {
                        skipped += 1
                    }
                }

                if (skipped == 0) {
                    "Backed up $uploaded photo(s) to your private Vault"
                } else {
                    "Backed up $uploaded photo(s), skipped $skipped " +
                        "(already backed up or unreadable)"
                }
            }
        }.getOrElse {
            "Photo backup failed: ${it.message ?: "Unknown error"}"
        })
    }
}

private fun queryFileName(resolver: ContentResolver, uri: Uri): String {
    resolver.query(uri, null, null, null, null)?.use { cursor ->
        val nameIndex = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)

        if (nameIndex >= 0 && cursor.moveToFirst()) {
            return cursor.getString(nameIndex)
        }
    }

    return "file"
}
