package com.macksie.app.ui.bank
import com.macksie.app.ui.theme.MacksieButton

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Button
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalClipboardManager
import androidx.compose.ui.text.AnnotatedString
import androidx.compose.ui.unit.dp
import com.macksie.app.bank.BankAddress
import com.macksie.app.bank.BankRepository
import com.macksie.app.bank.QrCode
import com.macksie.app.bank.TipLine
import com.macksie.app.ui.theme.TextPrimary
import com.macksie.app.ui.theme.TextSecondary

/** The Bank face's words, in one place (run #14): plain
 *  language, as runs #12/#13 set every word — this pass
 *  changes the look, never the wording's honesty. */
object BankWords {
    const val TITLE = "Bitcoin"
    const val WHAT =
        "The Bank holds the founder's Bitcoin wallet address. " +
            "Free books, music and films in Macksie carry a tip line that points here: " +
            "if you want to tip the founder, send Bitcoin to this address. " +
            "Macksie never charges anybody for anything."
    const val EMPTY_TITLE = "No wallet address yet."
    const val EMPTY_BODY =
        "The founder has not set up his Bitcoin wallet yet. " +
            "When he does, his address will appear here in words and as a code you can scan. " +
            "Until then there is no address to send tips to, and this page will not invent one."
    const val ADDRESS_LABEL = "Wallet address"
    const val COPY = "Copy the address"
    const val COPIED = "Copied."
    const val QR_LABEL = "Scan this code with a Bitcoin wallet app to get the address."
    const val LOAD_FAILED = "The Bank could not be read just now. Check your connection and try again."
    const val TRY_AGAIN = "Try again"
}

/**
 * The Bank's Bitcoin face (run #14): reads the Core's bank
 * road, shows the founder's address in words with a copy
 * button, and renders a QR of the address generated on this
 * phone (see [QrCode] — no network, no library). While the
 * road's address is null the face stands in its honest empty
 * state. The tip line under it reads the same value.
 */
@Composable
fun BankFace(repository: BankRepository, modifier: Modifier = Modifier) {
    var attempt by remember { androidx.compose.runtime.mutableIntStateOf(0) }
    var reading by remember { mutableStateOf<BankReading>(BankReading.Loading) }
    LaunchedEffect(attempt) {
        reading = BankReading.Loading
        reading = runCatching { repository.bankAddress() }.fold(
            onSuccess = { BankReading.Ready(it) },
            onFailure = { BankReading.Failed },
        )
    }
    Column(modifier = modifier.fillMaxWidth()) {
        Text(BankWords.TITLE, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
        Spacer(Modifier.height(4.dp))
        Text(BankWords.WHAT, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        Spacer(Modifier.height(12.dp))
        when (val state = reading) {
            BankReading.Loading -> Text(
                "Reading the Bank…",
                style = MaterialTheme.typography.bodyMedium,
                color = TextSecondary,
            )
            BankReading.Failed -> Column {
                Text(BankWords.LOAD_FAILED, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
                Spacer(Modifier.height(8.dp))
                MacksieButton(onClick = { attempt++ }) { Text(BankWords.TRY_AGAIN) }
            }
            is BankReading.Ready -> BankAddressBlock(state.value)
        }
    }
}

private sealed interface BankReading {
    data object Loading : BankReading
    data object Failed : BankReading
    data class Ready(val value: BankAddress) : BankReading
}

@Composable
fun BankAddressBlock(bank: BankAddress) {
    if (!bank.isSet) {
        Text(BankWords.EMPTY_TITLE, style = MaterialTheme.typography.titleMedium, color = TextPrimary)
        Spacer(Modifier.height(4.dp))
        Text(BankWords.EMPTY_BODY, style = MaterialTheme.typography.bodyMedium, color = TextSecondary)
        Spacer(Modifier.height(8.dp))
        Text(TipLine.UNSET_LINE, style = MaterialTheme.typography.bodySmall, color = TextSecondary)
        return
    }
    val address = bank.address!!
    val clipboard = LocalClipboardManager.current
    var copied by remember { mutableStateOf(false) }
    Text(BankWords.ADDRESS_LABEL, style = MaterialTheme.typography.labelMedium, color = TextPrimary)
    Spacer(Modifier.height(4.dp))
    Text(address, style = MaterialTheme.typography.bodyMedium, color = TextPrimary)
    Spacer(Modifier.height(8.dp))
    MacksieButton(onClick = {
        clipboard.setText(AnnotatedString(address))
        copied = true
    }) { Text(BankWords.COPY) }
    if (copied) {
        Spacer(Modifier.height(4.dp))
        Text(BankWords.COPIED, style = MaterialTheme.typography.bodySmall, color = TextSecondary)
    }
    val payload = bank.uri ?: "bitcoin:$address"
    val matrix = remember(payload) { QrCode.encode(payload) }
    if (matrix != null) {
        Spacer(Modifier.height(12.dp))
        QrMatrix(matrix, Modifier.size(180.dp))
        Spacer(Modifier.height(4.dp))
        Text(BankWords.QR_LABEL, style = MaterialTheme.typography.bodySmall, color = TextSecondary)
    }
    Spacer(Modifier.height(8.dp))
    Text(TipLine.lineFor(address), style = MaterialTheme.typography.bodySmall, color = TextSecondary)
}

/** The QR matrix drawn module by module, with its quiet zone. */
@Composable
fun QrMatrix(matrix: Array<BooleanArray>, modifier: Modifier = Modifier) {
    Canvas(modifier = modifier) {
        val quiet = 4
        val cells = matrix.size + quiet * 2
        val cell = size.minDimension / cells
        drawRect(Color.White, Offset.Zero, Size(size.minDimension, size.minDimension))
        for (y in matrix.indices) for (x in matrix.indices) {
            if (matrix[y][x]) {
                drawRect(
                    Color(0xFF1D2521),
                    Offset((x + quiet) * cell, (y + quiet) * cell),
                    Size(cell, cell),
                )
            }
        }
    }
}
