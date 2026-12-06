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
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.filled.Home
import androidx.compose.material.icons.filled.Message
import androidx.compose.material.icons.filled.Person
import androidx.compose.material.icons.filled.Apps
import androidx.compose.material.icons.filled.Dashboard
import androidx.compose.material3.Card
import androidx.compose.material3.CardDefaults
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.NavigationBar
import androidx.compose.material3.NavigationBarItem
import androidx.compose.material3.NavigationBarItemDefaults
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// ── Theme wrapper ─────────────────────────────────────────────────────────────

@Composable
fun MacksieTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = MMacksieColorScheme,
        typography = MMacksieTypography,
        content = content,
    )
}

// ── Card ──────────────────────────────────────────────────────────────────────

/**
 * Standard bordered panel card.
 * Border is semi-transparent gold (MGoldDim), never opaque dark gold.
 */
@Composable
fun MacksieCard(
    title: String? = null,
    modifier: Modifier = Modifier,
    content: @Composable () -> Unit,
) {
    Card(
        modifier = modifier.fillMaxWidth(),
        shape = RoundedCornerShape(MRadiusDp),
        colors = CardDefaults.cardColors(containerColor = MPanel),
        border = BorderStroke(width = 1.dp, color = MGoldDim),
    ) {
        Column(modifier = Modifier.padding(14.dp)) {
            if (title != null) {
                Text(
                    text = title.uppercase(),
                    style = MaterialTheme.typography.titleMedium,
                    color = MGold,
                )
                Spacer(modifier = Modifier.height(12.dp))
            }
            content()
        }
    }
}

// ── Section header ────────────────────────────────────────────────────────────

@Composable
fun SectionHeader(text: String) {
    Spacer(modifier = Modifier.height(4.dp))
    Text(
        text = text.uppercase(),
        style = MaterialTheme.typography.titleMedium,
        color = MGold,
    )
    Spacer(modifier = Modifier.height(10.dp))
}

// ── Divider ───────────────────────────────────────────────────────────────────

@Composable
fun SectionDivider() {
    Spacer(
        modifier = Modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MGoldDim),
    )
    Spacer(modifier = Modifier.height(16.dp))
}

// ── Label / value row ─────────────────────────────────────────────────────────

@Composable
fun Detail(label: String, value: String) {
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 5.dp),
    ) {
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = MMuted,
            modifier = Modifier.weight(0.36f),
        )
        Text(
            text = value,
            style = MaterialTheme.typography.bodyMedium,
            color = MParchment,
            modifier = Modifier.weight(0.64f),
        )
    }
}

// ── Sync state chip ───────────────────────────────────────────────────────────

/**
 * Honest state chip — color + text together, never color alone.
 * Maps to the shared state vocabulary from MACKSIE_FINAL_VISION_V1.md.
 */
enum class SyncStateKind {
    SYNCED,    // delivered / synced / verified
    PENDING,   // queued / local / degraded
    REVOKED,   // revoked
    FAILED,    // failed / offline
    UNKNOWN,   // unknown
}

fun syncStateKind(label: String): SyncStateKind = when {
    label.startsWith("Synced", ignoreCase = true)
        || label.startsWith("Delivered", ignoreCase = true)
        || label.startsWith("Verified", ignoreCase = true) -> SyncStateKind.SYNCED

    label.startsWith("Waiting", ignoreCase = true)
        || label.startsWith("Queued", ignoreCase = true)
        || label.startsWith("Pending", ignoreCase = true)
        || label.startsWith("Local", ignoreCase = true)
        || label.startsWith("Degraded", ignoreCase = true) -> SyncStateKind.PENDING

    label.startsWith("Revoked", ignoreCase = true)
        || label.startsWith("Ended", ignoreCase = true)
        || label.startsWith("Declined", ignoreCase = true) -> SyncStateKind.REVOKED

    label.startsWith("Failed", ignoreCase = true)
        || label.startsWith("Offline", ignoreCase = true) -> SyncStateKind.FAILED

    else -> SyncStateKind.UNKNOWN
}

@Composable
fun SyncChip(label: String, state: SyncStateKind = syncStateKind(label)) {
    val chipColor = when (state) {
        SyncStateKind.SYNCED  -> MGreen
        SyncStateKind.PENDING -> MAmber
        SyncStateKind.REVOKED -> MRed
        SyncStateKind.FAILED  -> MRed
        SyncStateKind.UNKNOWN -> MMuted
    }
    Row(
        modifier = Modifier
            .fillMaxWidth()
            .padding(vertical = 4.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp),
    ) {
        Spacer(
            modifier = Modifier
                .size(10.dp)
                .background(color = chipColor, shape = RoundedCornerShape(50)),
        )
        Text(
            text = label,
            style = MaterialTheme.typography.bodySmall,
            color = chipColor,
            fontWeight = FontWeight.Bold,
        )
    }
}

// ── Five-destination NavigationBar ────────────────────────────────────────────

/**
 * The five permanent shell destinations, per MACKSIE_FINAL_VISION_V1.md:
 *   Home (Manor) | Apps (Wards) | Macksie mark | Messages (Com) | Profile (Portrait)
 *
 * Uses Material3 NavigationBar instead of raw Text glyphs so it gains
 * proper accessibility semantics, touch targets, and ripple behaviour.
 */
enum class MacksieDestination(
    val label: String,
    val icon: ImageVector,
    val contentDescription: String,
) {
    HOME(
        label = "Home",
        icon = Icons.Filled.Home,
        contentDescription = "Home — Manor",
    ),
    MODULES(
        label = "Apps",
        icon = Icons.Filled.Apps,
        contentDescription = "Apps — all 18 Macksie Wards",
    ),
    MACKSIE(
        label = "",           // no label — crest icon only in centre
        icon = Icons.Filled.Dashboard,
        contentDescription = "Return to Manor",
    ),
    MESSAGES(
        label = "Messages",
        icon = Icons.Filled.Message,
        contentDescription = "Messages — Com",
    ),
    PROFILE(
        label = "Profile",
        icon = Icons.Filled.Person,
        contentDescription = "Profile — Portrait",
    ),
}

@Composable
fun MacksieNavigationBar(
    selected: MacksieDestination,
    onSelect: (MacksieDestination) -> Unit,
) {
    NavigationBar(
        containerColor = MPanel,
        tonalElevation = 0.dp,
        modifier = Modifier
            .fillMaxWidth()
            .height(MDockHeightDp),
    ) {
        MacksieDestination.entries.forEach { dest ->
            val isSelected = dest == selected
            val isMark = dest == MacksieDestination.MACKSIE

            NavigationBarItem(
                selected = isSelected,
                onClick = { onSelect(dest) },
                icon = {
                    Icon(
                        imageVector = dest.icon,
                        contentDescription = dest.contentDescription,
                        modifier = if (isMark) Modifier.size(28.dp) else Modifier.size(22.dp),
                    )
                },
                label = if (isMark) null else ({
                    Text(
                        text = dest.label.uppercase(),
                        style = MaterialTheme.typography.labelSmall,
                        fontSize = 8.sp,
                    )
                }),
                alwaysShowLabel = !isMark,
                colors = NavigationBarItemDefaults.colors(
                    selectedIconColor       = if (isMark) MGold else MGold,
                    selectedTextColor       = MGold,
                    indicatorColor          = Color(0xFF17130A),
                    unselectedIconColor     = MMuted,
                    unselectedTextColor     = MMuted,
                ),
            )
        }
    }
}
