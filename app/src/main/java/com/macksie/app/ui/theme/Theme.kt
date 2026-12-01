package com.macksie.app.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Surface
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/**
 * THE MODERN SYSTEM (reimagination 2026-11-30, founder's order: the
 * whole project reimagined — completely different, better, more
 * modern; see files/DESIGN-APP.md). A clean contemporary product
 * palette: neutral near-black surfaces, flat (no glass, no glow, no
 * starfield), hairline borders, one vivid accent. The golden lattice
 * and the cosmic violet are retired everywhere.
 *
 * Canonical tokens stand first; the legacy names below them are
 * stable handles the faces already import, re-pointed at the new
 * values so every screen lands in the new system at once.
 */
val Ink = Color(0xFF0B0B0D)            // app background: neutral near-black
val SurfaceTone = Color(0xFF151518)    // the standard surface
val SurfaceRaised = Color(0xFF1C1C21)  // raised surface
val SurfaceHighest = Color(0xFF232329) // highest surface / filled fields
val LineTone = Color(0xFF2A2A31)       // borders, etched lines
val TextPrimary = Color(0xFFF5F5F4)    // primary text
val TextSecondary = Color(0xFFA3A3AD)  // secondary text
val TextTertiary = Color(0xFF63636D)   // tertiary text
val Accent = Color(0xFF2FD6B5)         // the one accent: signal mint
val AccentBright = Color(0xFF8CF2DC)   // bright accent: selected marks
val AccentDeep = Color(0xFF0E5F50)     // deep accent: faint threads
val AccentContainer = Color(0xFF123B34) // accent-tinted container
val OnAccent = Color(0xFF03211B)       // ink on the accent

// ---- Legacy handles, re-pointed (the Tablet Standard set) ----
val Stone = Color(0xFF101013)        // background (was carved dark stone)
val StoneRaised = SurfaceRaised      // raised surface
val StoneLine = LineTone             // etched lines / cell borders
val Parchment = TextPrimary          // primary text
val ParchmentDim = TextSecondary     // secondary text
val Brass = Color(0xFF55555F)        // graphite: quiet metal lines

// ---- Legacy handles, re-pointed (the Cosmic Field set) ----
val VoidBlack = Ink                       // the field's edge
val IndigoDeep = SurfaceTone              // mid-distance surface
val NebulaCore = Color(0xFF1B1B20)        // the backdrop's faint heart
val GlassVioletTop = SurfaceHighest       // cell fill, lit edge
val GlassVioletBottom = Color(0xFF131316) // cell fill, shadowed edge
val VioletGlow = Accent                   // the marks
val VioletPale = TextSecondary            // hairlines, secondary marks
val Starlight = TextPrimary               // numbers, primary text
val GoldBright = Accent                   // selection, the centre's ring
val GoldPale = AccentBright               // selected numbers
val GoldCore = Color(0xFFE6FFFA)          // the centre's core
val InkOnGold = OnAccent                  // ink on the accent
val GlassPanel = SurfaceTone              // panel surface
val GlassLine = LineTone                  // outlines

private val MacksieColors = darkColorScheme(
    primary = Accent,
    onPrimary = OnAccent,
    primaryContainer = AccentContainer,
    onPrimaryContainer = Color(0xFFC9F7EE),
    secondary = AccentBright,
    onSecondary = OnAccent,
    secondaryContainer = Color(0xFF1E2A27),
    onSecondaryContainer = Color(0xFFC9F7EE),
    background = Ink,
    onBackground = TextPrimary,
    surface = SurfaceTone,
    onSurface = TextPrimary,
    surfaceVariant = SurfaceRaised,
    onSurfaceVariant = TextSecondary,
    outline = Color(0xFF2E2E36),
    outlineVariant = Color(0xFF222228),
    error = Color(0xFFE5484D),
    onError = Color(0xFFFFFFFF),
)

/**
 * One type scale for the whole app: tight, quiet hierarchy.
 * System face only — the app carries no font files. Sizes are the
 * old scale (words are content); the register is new — SemiBold
 * heads, near-zero tracking, labels at a calm 0.06em (the retired
 * tablet standard tracked its capitals at 0.14em).
 */
private val MacksieTypography = Typography(
    headlineMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 28.sp, lineHeight = 36.sp, letterSpacing = (-0.01).em,
    ),
    headlineSmall = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 23.sp, lineHeight = 31.sp, letterSpacing = 0.em,
    ),
    titleLarge = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 20.sp, lineHeight = 28.sp, letterSpacing = 0.em,
    ),
    titleMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 16.sp, lineHeight = 24.sp, letterSpacing = 0.01.em,
    ),
    bodyLarge = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 17.sp, lineHeight = 27.sp, letterSpacing = 0.em,
    ),
    bodyMedium = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 23.sp,
    ),
    bodySmall = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 13.sp, lineHeight = 19.sp,
    ),
    labelLarge = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 14.sp, lineHeight = 20.sp, letterSpacing = 0.06.em,
    ),
    labelMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 12.sp, lineHeight = 16.sp, letterSpacing = 0.06.em,
    ),
)

/** Contemporary radii: soft, consistent, product-register. */
private val MacksieShapes = Shapes(
    extraSmall = RoundedCornerShape(8.dp),
    small = RoundedCornerShape(12.dp),
    medium = RoundedCornerShape(16.dp),
    large = RoundedCornerShape(20.dp),
    extraLarge = RoundedCornerShape(28.dp),
)

@Composable
fun MacksieTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = MacksieColors,
        typography = MacksieTypography,
        shapes = MacksieShapes,
        content = content,
    )
}

/**
 * The backdrop for any screen: flat ink — a quiet canvas, not a
 * night sky. (The retired field drew a violet nebula and ninety
 * seeded stars; the modern canvas is flat so the content carries
 * the colour.)
 */
@Composable
fun CosmicField(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(modifier = modifier.fillMaxSize().background(Ink)) {
        content()
    }
}

/**
 * The row rule, kept from the design pass and re-toned: a list's
 * rows stand apart by one hairline of white at 9% — never by a
 * bordered box around each row. A row ends with this line; the
 * next begins under it.
 */
@Composable
fun Hairline(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(Starlight.copy(alpha = 0.09f)),
    )
}

/**
 * A panel: flat solid surface, one hairline border, generous
 * padding, no shadow and no translucency. (The retired panel was
 * a sheet of glass floating on the field; the modern panel is a
 * card standing on the canvas.) Every screen that holds words
 * holds them on this.
 */
@Composable
fun TabletPanel(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(24.dp),
        color = SurfaceTone,
        contentColor = TextPrimary,
        border = BorderStroke(1.dp, Starlight.copy(alpha = 0.08f)),
        shadowElevation = 0.dp,
    ) {
        Column(modifier = Modifier.padding(20.dp), content = content)
    }
}
