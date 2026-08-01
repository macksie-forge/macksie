package com.macksie.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

val MacksieYellow = Color(0xFFFFD400)
val MacksieBackground = Color(0xFF090909)
val MacksiePanel = Color(0xFF171717)
val MacksieBorder = Color(0xFF303030)
val MacksieMuted = Color(0xFFA7A7A7)
val MacksieGood = Color(0xFF7BC96F)
val MacksieWarn = Color(0xFFFFB347)
val MacksieDanger = Color(0xFFFF6B6B)

@Composable
fun MacksieTheme(content: @Composable () -> Unit) {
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
fun MacksieCard(
    title: String?,
    content: @Composable () -> Unit,
) {
    Card(
        modifier = Modifier.fillMaxWidth(),
        shape = RoundedCornerShape(18.dp),
        colors = CardDefaults.cardColors(
            containerColor = MacksiePanel,
        ),
        border = BorderStroke(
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
fun SectionHeader(text: String) {
    Spacer(modifier = Modifier.height(4.dp))

    Text(
        text = text,
        color = MacksieYellow,
        fontWeight = FontWeight.Black,
        fontSize = 15.sp,
    )

    Spacer(modifier = Modifier.height(10.dp))
}

@Composable
fun SectionDivider() {
    Spacer(
        modifier = Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MacksieBorder),
    )
    Spacer(modifier = Modifier.height(16.dp))
}

@Composable
fun Detail(label: String, value: String) {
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

/** Honest sync-state chip: green only when the API says delivered. */
@Composable
fun SyncChip(label: String, state: SyncStateKind) {
    val color = when (state) {
        SyncStateKind.SYNCED -> MacksieGood
        SyncStateKind.WAITING -> MacksieWarn
        SyncStateKind.REVOKED -> MacksieDanger
        SyncStateKind.ENDED -> MacksieMuted
        SyncStateKind.UNKNOWN -> MacksieMuted
    }

    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Spacer(
            modifier = Modifier
                .background(
                    color = color,
                    shape = RoundedCornerShape(6.dp),
                )
                .width(12.dp)
                .height(12.dp),
        )

        Text(
            text = label,
            color = color,
            fontWeight = FontWeight.Bold,
        )
    }
}

enum class SyncStateKind {
    SYNCED,
    WAITING,
    REVOKED,
    ENDED,
    UNKNOWN,
}

/** Maps an honest sync-state label to the chip kind that colors it. */
fun syncStateKind(label: String): SyncStateKind = when {
    label.startsWith("Synced") -> SyncStateKind.SYNCED
    label.startsWith("Waiting") || label.startsWith("Revocation waiting") ->
        SyncStateKind.WAITING
    label.startsWith("Revoked") -> SyncStateKind.REVOKED
    label == "Ended" || label == "Declined" -> SyncStateKind.ENDED
    else -> SyncStateKind.UNKNOWN
}
