package com.macksie.home

/**
 * MacksieTokens — canonical design tokens for the Android surface.
 *
 * Mirror of frontend/src/styles/tokens.css.
 * Visual contract: docs/MACKSIE_FINAL_VISION_V1.md
 *
 * Rules:
 * - No raw color literals elsewhere in the app. Import from here.
 * - Gold is the only primary action color.
 * - State colors are always accompanied by text — never color alone.
 * - MGoldDim is the standard border — semi-transparent, never opaque dark gold.
 */

import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

// ── Canvas ───────────────────────────────────────────────────────────────────

/** Base black canvas — #050606 */
val MBlack = Color(0xFF050606)

/** Deepest ink, text on light surfaces — #080704 */
val MInk = Color(0xFF080704)

/** Raised card / panel — #0b0d0d */
val MPanel = Color(0xFF0B0D0D)

/** Double-raised panel — #141412 */
val MPanelRaised = Color(0xFF141412)

// ── Gold (only primary action color) ────────────────────────────────────────

/** Flag gold — borders, active states, primary actions — #f5b916 */
val MGold = Color(0xFFF5B916)

/** Bright gold — hover, focus ring, pressed — #ffd44a */
val MGoldBright = Color(0xFFFFD44A)

/** Hairline border gold — 25% opacity. Use for panel borders. */
val MGoldDim = Color(0x40F5B916)

/** Stronger border gold — 58% opacity. Use for active/focus borders. */
val MGoldMid = Color(0x94F5B916)

// ── Text ─────────────────────────────────────────────────────────────────────

/** Primary body text — warm parchment — #eee4ca */
val MParchment = Color(0xFFEEE4CA)

/** Text on parchment/light surfaces — #17140e */
val MPaperInk = Color(0xFF17140E)

/** Secondary labels, timestamps, metadata — #8d8674 */
val MMuted = Color(0xFF8D8674)

// ── State colors — always paired with plain-language text ────────────────────

/** Verified / healthy / online — #68d477 */
val MGreen = Color(0xFF68D477)

/** Pending / degraded / queued — #dc922a */
val MAmber = Color(0xFFDC922A)

/** Failed / revoked / error — #b7594b */
val MRed = Color(0xFFB7594B)

/** Deep danger / wax seal — #9d2418 */
val MWax = Color(0xFF9D2418)

// ── Ward accent palette (subordinate; gold stays primary) ────────────────────

val MAccentManor     = Color(0xFF7D6FA0)
val MAccentPlaza     = Color(0xFF69A87F)
val MAccentHerald    = Color(0xFFC99B62)
val MAccentPortrait  = Color(0xFFBA7987)
val MAccentCourt     = Color(0xFF85869B)
val MAccentVault     = Color(0xFF4C7FA7)
val MAccentSanctuary = Color(0xFF709271)
val MAccentBeacon    = Color(0xFF72A3CD)
val MAccentHarp      = Color(0xFFA07A5A)
val MAccentIvy       = Color(0xFF6A9A6A)
val MAccentTreasury  = Color(0xFFC7A765)
val MAccentPatronage = Color(0xFFA07090)
val MAccentFaire     = Color(0xFFB08060)
val MAccentGuild     = Color(0xFF5E9690)
val MAccentMelee     = Color(0xFF8A6A3A)
val MAccentSentinel  = Color(0xFF7A7A8A)
val MAccentChronicle = Color(0xFF6A8A7A)
val MAccentForge     = Color(0xFF8A7A5A)

// ── Typography ───────────────────────────────────────────────────────────────

/** Monospace — protocol data, addresses, timestamps, status labels, control labels. */
val MFontMono: FontFamily = FontFamily.Monospace

/** Serif — Ward names and proclamation headers ONLY. */
val MFontSerif: FontFamily = FontFamily.Serif

/** Sans — conversational content, body copy. */
val MFontSans: FontFamily = FontFamily.SansSerif

val MMacksieTypography = Typography(
    // Ward names / proclamation titles — serif
    headlineLarge = TextStyle(
        fontFamily = MFontSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 22.sp,
        color = MParchment,
    ),
    headlineMedium = TextStyle(
        fontFamily = MFontSerif,
        fontWeight = FontWeight.Bold,
        fontSize = 18.sp,
        color = MParchment,
    ),
    // Section headers — monospace uppercase
    titleLarge = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Black,
        fontSize = 13.sp,
        letterSpacing = 0.10.sp,
        color = MGold,
    ),
    titleMedium = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Bold,
        fontSize = 11.sp,
        letterSpacing = 0.08.sp,
        color = MGold,
    ),
    titleSmall = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Bold,
        fontSize = 9.sp,
        letterSpacing = 0.08.sp,
        color = MMuted,
    ),
    // Body — sans for readability
    bodyLarge = TextStyle(
        fontFamily = MFontSans,
        fontWeight = FontWeight.Normal,
        fontSize = 14.sp,
        color = MParchment,
    ),
    bodyMedium = TextStyle(
        fontFamily = MFontSans,
        fontWeight = FontWeight.Normal,
        fontSize = 12.sp,
        color = MParchment,
    ),
    bodySmall = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Normal,
        fontSize = 10.sp,
        color = MMuted,
    ),
    // Labels — always monospace
    labelLarge = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Bold,
        fontSize = 10.sp,
        letterSpacing = 0.10.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Normal,
        fontSize = 9.sp,
        letterSpacing = 0.08.sp,
    ),
    labelSmall = TextStyle(
        fontFamily = MFontMono,
        fontWeight = FontWeight.Normal,
        fontSize = 8.sp,
        letterSpacing = 0.06.sp,
        color = MMuted,
    ),
)

// ── Material3 color scheme ────────────────────────────────────────────────────

val MMacksieColorScheme = darkColorScheme(
    primary            = MGold,
    onPrimary          = MInk,
    primaryContainer   = Color(0xFF2A1E00),
    onPrimaryContainer = MGoldBright,

    secondary          = MMuted,
    onSecondary        = MBlack,

    background         = MBlack,
    onBackground       = MParchment,

    surface            = MPanel,
    onSurface          = MParchment,
    surfaceVariant     = MPanelRaised,
    onSurfaceVariant   = MMuted,

    outline            = MGoldDim,
    outlineVariant     = MGoldMid,

    error              = MRed,
    onError            = MParchment,
    errorContainer     = MWax,
    onErrorContainer   = MParchment,
)

// ── Geometry ─────────────────────────────────────────────────────────────────

/** Standard corner radius — small, never soft consumer bubbles */
val MRadiusDp: Dp = 4.dp

/** Large panel corner radius */
val MRadiusLgDp: Dp = 6.dp

/** Bottom navigation height */
val MDockHeightDp: Dp = 66.dp

/** Top app bar height */
val MTopBarHeightDp: Dp = 64.dp

// ---------------------------------------------------------------------------
// Legacy token aliases
//
// Seven screens (Manor, Kin, Com, More, Portrait, Modules, WardDetail) were
// written against an older `Macksie*` naming scheme before this file
// introduced the `M*` names. Nothing ever defined the old names, so the whole
// Android app failed to compile: "Unresolved reference 'MacksieYellow'".
//
// These aliases unblock the build without a risky mass-rename across seven
// files. They are a bridge, not a second source of truth — every value below
// points at the canonical token above it. New code should use the `M*` names,
// and the screens should be migrated so this block can be deleted.
// ---------------------------------------------------------------------------

/** @see MGold */
val MacksieYellow = MGold

/** @see MGreen — verified / healthy / online */
val MacksieGood = MGreen

/** @see MAmber — pending / degraded / queued */
val MacksieWarn = MAmber

/** @see MMuted — secondary labels and timestamps */
val MacksieMuted = MMuted

/** @see MPanel — raised card and bar surface */
val MacksiePanel = MPanel

/** @see MGoldDim — the 1 px gold hairline on every panel edge */
val MacksieBorder = MGoldDim

/** @see MRed — failed / revoked / error */
val MacksieDanger = MRed
