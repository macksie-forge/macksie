package com.macksie.app.tv

import android.content.Context
import android.content.Intent
import android.os.storage.StorageManager
import androidx.activity.compose.BackHandler
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp

/** What this TV can say about drives plugged into it. Read-only facts, no file access. */
data class UsbReading(val drives: List<String>, val pickerPresent: Boolean)

object UsbProbe {
    /** Mounted removable volumes, by the system's own name for them, and whether a system file picker exists. */
    fun read(context: Context): UsbReading {
        val sm = context.getSystemService(Context.STORAGE_SERVICE) as StorageManager
        val drives = sm.storageVolumes
            .filter { it.isRemovable && it.state == android.os.Environment.MEDIA_MOUNTED }
            .map { it.getDescription(context) }
        val picker = Intent(Intent.ACTION_OPEN_DOCUMENT_TREE)
        val present = picker.resolveActivity(context.packageManager) != null
        return UsbReading(drives, present)
    }

    /** The plain-words status for a reading. */
    fun words(r: UsbReading): String = when {
        r.drives.isEmpty() -> "No USB drive is plugged into this TV."
        r.pickerPresent -> "Found: ${r.drives.joinToString()}. The TV's own file picker can open it; Macksie does not copy or upload anything from it."
        else -> "Found: ${r.drives.joinToString()}. This TV has no file picker for apps, so Macksie cannot browse it. Use the TV's own media player for drive files."
    }
}

@Composable
fun TvUsb(onBack: () -> Unit) {
    val context = LocalContext.current
    var reading by remember { mutableStateOf(UsbProbe.read(context)) }
    BackHandler(onBack = onBack)
    Column(Modifier.fillMaxSize().padding(horizontal = 64.dp, vertical = 40.dp), verticalArrangement = Arrangement.Top) {
        Text("USB", style = TvType.Title)
        Spacer(Modifier.height(16.dp))
        Text(UsbProbe.words(reading), style = TvType.Body)
        Spacer(Modifier.height(24.dp))
        androidx.compose.foundation.layout.Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
            TvButton("Back", onClick = onBack)
            TvButton("Look again", onClick = { reading = UsbProbe.read(context) })
        }
    }
}
