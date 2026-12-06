package com.macksie.home

/**
 * MacksieTokens — canonical design tokens for the Android surface.
 *
 * Mirror of frontend/src/styles/tokens.css.
 * Shared visual system: midnight surfaces, portal mint, clear status colors.
 *
 * Rules:
 * - No raw color literals elsewhere in the app. Import from here.
 * - Portal mint is the brand and primary action color.
 * - State colors are always accompanied by text — never color alone.
 * - MGoldDim is retained as a compatibility name for the mint hairline border.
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
val MBlack = Color(0xFF080B13)

/** Deepest ink, text on light surfaces — #080704 */
val MInk = Color(0xFF111625)

/** Raised card / panel — #0b0d0d */
val MPanel = Color(0xFF101624)

/** Double-raised panel — #141412 */
val MPanelRaised = Color(0xFF182134)

// ── Gold (only primary action color) ────────────────────────────────────────

/** Portal mint — borders, active states, primary actions. */
val MGold = Color(0xFF92E8CA)

/** Bright mint — hover, focus ring, pressed. */
val MGoldBright = Color(0xFFC1FFE9)

/** Hairline mint border — use for panel edges. */
val MGoldDim = Color(0x3092E8CA)

/** Stronger mint border — use for active/focus borders. */
val MGoldMid = Color(0x8592E8CA)

// ── Text ─────────────────────────────────────────────────────────────────────

/** Primary body text. */
val MParchment = Color(0xFFEDF2FB)

/** Text on light surfaces. */
val MPaperInk = Color(0xFF111625)

/** Secondary labels, timestamps, metadata — #8d8674 */
val MMuted = Color(0xFF9AA8BC)

// ── State colors — always paired with plain-language text ────────────────────

/** Verified / healthy / online — #68d477 */
val MGreen = Color(0xFF92E8CA)

/** Pending / degraded / queued — #dc922a */
val MAmber = Color(0xFFF5BD78)

/** Failed / revoked / error — #b7594b */
val MRed = Color(0xFFFF8E9B)

/** Deep danger / wax seal — #9d2418 */
val MWax = Color(0xFFC84C68)

// ── Ward accent palette (subordinate to the portal mint) ─────────────────────

val MAccentManor     = Color(0xFFA89BFF)
val MAccentPlaza     = Color(0xFF8DE0BD)
val MAccentHerald    = Color(0xFFFFC18A)
val MAccentPortrait  = Color(0xFFFF9EB4)
val MAccentCourt     = Color(0xFFB6B7FF)
val MAccentVault     = Color(0xFF83C8FF)
val MAccentSanctuary = Color(0xFF7EE2D0)
val MAccentBeacon    = Color(0xFF77D8EF)
val MAccentHarp      = Color(0xFFD9ADFF)
val MAccentIvy       = Color(0xFF9CDDA0)
val MAccentTreasury  = Color(0xFFFFD274)
val MAccentPatronage = Color(0xFFF2A8D5)
val MAccentFaire     = Color(0xFFFFAD8E)
val MAccentGuild     = Color(0xFF78DDD0)
val MAccentMelee     = Color(0xFFFFA77F)
val MAccentSentinel  = Color(0xFFAEBBE2)
val MAccentChronicle = Color(0xFFA8D5BC)
val MAccentForge     = Color(0xFFBDADFF)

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
    primaryContainer   = Color(0xFF17332E),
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
