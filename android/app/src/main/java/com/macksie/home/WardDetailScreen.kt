package com.macksie.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * Honest destination for a Ward whose complete Android workflow is not wired
 * yet. The concept boards remain the target; this screen never turns their
 * illustrative content into fabricated local state.
 */
@Composable
fun WardDetailScreen(ward: Ward, onBack: () -> Unit) {
    val stateColor = when (ward.status) {
        "live" -> MacksieGood
        "progress" -> MacksieWarn
        else -> MacksieMuted
    }

    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(10.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
    ) {
        Surface(
            color = MacksiePanel,
            shape = RoundedCornerShape(3.dp),
            border = BorderStroke(1.dp, MacksieBorder),
        ) {
            Column(
                modifier = Modifier.padding(14.dp),
                verticalArrangement = Arrangement.spacedBy(8.dp),
            ) {
                Text(
                    text = ward.statusLabel,
                    color = stateColor,
                    fontSize = 9.sp,
                    fontWeight = FontWeight.Black,
                    letterSpacing = 1.sp,
                )
                Text(
                    text = ward.name.uppercase(),
                    color = MacksieYellow,
                    fontSize = 25.sp,
                    fontWeight = FontWeight.Black,
                )
                Text(text = ward.tagline, color = Color.White, fontSize = 14.sp)
            }
        }

        BoundaryPanel(
            title = "AVAILABLE ON THIS PHONE",
            lines = listOf(
                "The shared Macksie identity and five-destination shell",
                "This Ward's canonical place in the 18-module launcher",
                "Local-first navigation while Core state is unavailable",
            ),
            color = MacksieGood,
        )
        BoundaryPanel(
            title = "NOT COMPLETE YET",
            lines = listOf(
                "The full ${ward.name} workflow shown in the concept boards",
                "Live Android data and actions for this Ward",
                "Phone interaction and offline-state acceptance evidence",
            ),
            color = MacksieWarn,
        )

        Text(
            text = "TRUTH BOUNDARY",
            color = MacksieYellow,
            fontSize = 10.sp,
            fontWeight = FontWeight.Black,
            letterSpacing = 1.sp,
        )
        Text(
            text = "This destination describes the real implementation boundary. " +
                "It does not present concept balances, people, media, health, or activity as live data.",
            color = MacksieMuted,
            fontSize = 11.sp,
        )

        Button(
            onClick = onBack,
            colors = ButtonDefaults.buttonColors(
                containerColor = MacksieYellow,
                contentColor = Color.Black,
            ),
            shape = RoundedCornerShape(3.dp),
            modifier = Modifier.fillMaxWidth(),
        ) {
            Text("BACK TO ALL MODULES", fontWeight = FontWeight.Black)
        }
    }
}

@Composable
private fun BoundaryPanel(title: String, lines: List<String>, color: Color) {
    Surface(
        color = MacksiePanel,
        shape = RoundedCornerShape(3.dp),
        border = BorderStroke(1.dp, MacksieBorder),
        modifier = Modifier.fillMaxWidth(),
    ) {
        Column(
            modifier = Modifier.padding(12.dp),
            verticalArrangement = Arrangement.spacedBy(8.dp),
        ) {
            Text(
                text = title,
                color = color,
                fontSize = 10.sp,
                fontWeight = FontWeight.Black,
                letterSpacing = 1.sp,
            )
            lines.forEach { line ->
                Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    Text(text = "■", color = color, fontSize = 7.sp)
                    Text(text = line, color = Color.White, fontSize = 11.sp)
                }
            }
        }
    }
}
