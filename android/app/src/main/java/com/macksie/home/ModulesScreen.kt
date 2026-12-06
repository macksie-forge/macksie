package com.macksie.home

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.clickable
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

private val moduleGlyphs = mapOf(
    "manor" to "⌂", "plaza" to "♟", "herald" to "▤", "portrait" to "◉",
    "court" to "⚖", "vault" to "▣", "sanctuary" to "♨", "beacon" to "⌁",
    "harp" to "♫", "ivy" to "◒", "treasury" to "$", "patronage" to "♡",
    "faire" to "⚑", "guild" to "♜", "melee" to "♠", "sentinel" to "◇",
    "chronicle" to "▥", "forge" to "<>",
)

@Composable
fun ModulesScreen(onOpen: (String) -> Unit) {
    Column(
        modifier = Modifier
            .fillMaxSize()
            .verticalScroll(rememberScrollState())
            .padding(horizontal = 10.dp, vertical = 8.dp),
        verticalArrangement = Arrangement.spacedBy(6.dp),
    ) {
        Text(
            text = "YOUR MACKSIE APPS · 18 WARDS",
            color = MacksieMuted,
            fontSize = 11.sp,
            fontWeight = FontWeight.Bold,
            letterSpacing = 1.2.sp,
        )

        MACKSIE_WARDS.chunked(3).forEach { modules ->
            Row(
                modifier = Modifier.fillMaxWidth(),
                horizontalArrangement = Arrangement.spacedBy(6.dp),
            ) {
                modules.forEach { module ->
                    ModuleTile(module, Modifier.weight(1f), onOpen)
                }
                repeat(3 - modules.size) { Spacer(modifier = Modifier.weight(1f)) }
            }
        }

    }
}

@Composable
private fun ModuleTile(module: Ward, modifier: Modifier, onOpen: (String) -> Unit) {
    Surface(
        modifier = modifier.clickable { onOpen(module.slug) },
        shape = RoundedCornerShape(3.dp),
        color = MacksiePanel,
        border = BorderStroke(1.dp, MacksieBorder),
    ) {
        Column(
            modifier = Modifier.padding(horizontal = 5.dp, vertical = 9.dp),
            horizontalAlignment = Alignment.CenterHorizontally,
        ) {
            Text(
                text = moduleGlyphs[module.slug] ?: "M",
                color = MacksieYellow,
                fontSize = 25.sp,
                fontWeight = FontWeight.Black,
            )
            Text(
                text = module.name,
                color = Color.White,
                fontSize = 12.sp,
                fontWeight = FontWeight.Bold,
                textAlign = TextAlign.Center,
            )
            Text(
                text = module.statusLabel,
                color = when (module.status) {
                    "live" -> MacksieGood
                    "progress" -> MacksieWarn
                    else -> MacksieMuted
                },
                fontSize = 7.sp,
                textAlign = TextAlign.Center,
            )
        }
    }
}
