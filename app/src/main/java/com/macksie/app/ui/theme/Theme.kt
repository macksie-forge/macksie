package com.macksie.app.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Shapes
import androidx.compose.material3.Surface
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clip
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/**
 * THE MIDNIGHT GARDEN (2026-12-01, founder's order: the desktop app,
 * the Android app and the website all look basically the same — one
 * visual system, DESIGN.md is the reference). A deep blue ground at
 * dusk, jewel-bright wing colours (sky → iris → rose → peach), the
 * iris alone as the working accent, serif display type over clean
 * sans text, soft surface cards with hairline borders. The
 * 2026-11-30 mint system is superseded, exactly as on the web.
 *
 * Canonical tokens stand first; the legacy names below them are
 * stable handles the faces already import, re-pointed at the Garden
 * values so every screen lands in the new system at once.
 */
val Ink = Color(0xFF0E1220)            // app background: the midnight ground
val SurfaceTone = Color(0xFF171D30)    // the standard surface
val SurfaceRaised = Color(0xFF1F2740)  // raised surface
// DERIVED (no Garden counterpart): one step above SurfaceRaised, on
// the same step the Garden takes from surface to raised.
val SurfaceHighest = Color(0xFF293350) // highest surface / filled fields
val LineTone = Color(0xFF2E3852)       // borders, etched lines
val TextPrimary = Color(0xFFF7F5FF)    // primary text
val TextSecondary = Color(0xFFB9BED6)  // secondary text
val TextTertiary = Color(0xFF7C84A3)   // tertiary text
val Accent = Color(0xFFB79CFF)         // the one accent: iris
val AccentBright = Color(0xFFE4D9FF)   // bright accent: selected marks
// DERIVED: a dark iris tint (the Garden names no deep accent; this is
// the iris darkened toward the ground, for faint threads).
val AccentDeep = Color(0xFF5B4A9E)     // deep accent: faint threads
// DERIVED: a dark iris container tint, the iris mixed into the
// surface tone, for accent-tinted containers.
val AccentContainer = Color(0xFF241B3D) // accent-tinted container
val OnAccent = Color(0xFF17102B)       // ink on the accent
val ErrorRed = Color(0xFFFF8A93)       // error words and marks
val Success = Color(0xFF68D477)        // verified / healthy / online (the Garden's desktop green)

// ---- The wing gradient's stops (DESIGN.md) ----
// The iris stop is the Accent itself; the other three are art
// colours that ride the gradient and the butterfly dress.
val WingSky = Color(0xFF8FD0FF)
val WingRose = Color(0xFFF2A7C3)
val WingPeach = Color(0xFFFFC98A)

/**
 * The wing gradient (sky → iris 45% → rose 80% → peach), the
 * Garden's signature: primary buttons, featured borders, the
 * butterfly itself on the web. Material buttons take scheme
 * colours, so the theme exposes this as a token brush for the
 * screens that dress a primary action or a featured border.
 */
val WingGradient: Brush = Brush.linearGradient(
    colorStops = arrayOf(
        0f to WingSky,
        0.45f to Accent,
        0.8f to WingRose,
        1f to WingPeach,
    ),
)

// ---- Legacy handles, re-pointed (the Tablet Standard set) ----
val Stone = Ink                      // background (was carved dark stone)
val StoneRaised = SurfaceRaised      // raised surface
val StoneLine = LineTone             // etched lines / cell borders
val Parchment = TextPrimary          // primary text
val ParchmentDim = TextSecondary     // secondary text
val Brass = TextTertiary             // quiet metal lines, now the faint tone

// ---- Legacy handles, re-pointed (the Cosmic Field set) ----
val VoidBlack = Ink                       // the field's edge
val IndigoDeep = SurfaceTone              // mid-distance surface
val NebulaCore = SurfaceTone              // the backdrop's faint heart
val GlassVioletTop = SurfaceHighest       // cell fill, lit edge
val GlassVioletBottom = Ink               // cell fill, shadowed edge
val VioletGlow = Accent                   // the marks
val VioletPale = TextSecondary            // hairlines, secondary marks
val Starlight = TextPrimary               // numbers, primary text
val GoldBright = Accent                   // selection, the centre's ring
val GoldPale = AccentBright               // selected numbers
val GoldCore = AccentBright               // the centre's core
val InkOnGold = OnAccent                  // ink on the accent
val GlassPanel = SurfaceTone              // panel surface
val GlassLine = LineTone                  // outlines

private val MacksieColors = darkColorScheme(
    primary = Accent,
    onPrimary = OnAccent,
    primaryContainer = AccentContainer,
    onPrimaryContainer = AccentBright,
    secondary = AccentBright,
    onSecondary = OnAccent,
    // DERIVED: a dark iris tint one step above AccentContainer.
    secondaryContainer = Color(0xFF2A2145),
    onSecondaryContainer = AccentBright,
    background = Ink,
    onBackground = TextPrimary,
    surface = SurfaceTone,
    onSurface = TextPrimary,
    surfaceVariant = SurfaceRaised,
    onSurfaceVariant = TextSecondary,
    outline = LineTone,
    // DERIVED: the line tone darkened one step, for quiet variants.
    outlineVariant = Color(0xFF232B42),
    error = ErrorRed,
    onError = OnAccent,
)

/**
 * One type scale for the whole app. Display and headline styles
 * take a serif family — FontFamily.Serif, the platform serif,
 * standing in for the Garden's Georgia (DESIGN.md allows platform
 * differences of size and navigation only; the serif intent is
 * what carries). Body stays the system sans. The app carries no
 * font files.
 */
private val MacksieTypography = Typography(
    headlineMedium = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold, fontSize = 28.sp, lineHeight = 36.sp, letterSpacing = (-0.01).em,
    ),
    headlineSmall = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold, fontSize = 23.sp, lineHeight = 31.sp, letterSpacing = 0.em,
    ),
    titleLarge = TextStyle(
        fontFamily = FontFamily.Serif,
        fontWeight = FontWeight.SemiBold, fontSize = 20.sp, lineHeight = 28.sp, letterSpacing = 0.em,
    ),
    titleMedium = TextStyle(
        fontFamily = FontFamily.Serif,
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

/** The Garden's radii: cards 16–20dp, inputs 12dp, buttons pill. */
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
 * The backdrop for any screen: the midnight ground wearing the
 * Garden's two soft radial glows — violet at the top, rose at the
 * bottom, never above 8% opacity, static (nothing animates). This
 * is the app's one root background (MainActivity sets it around
 * the whole shell).
 */
@Composable
fun CosmicField(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(modifier = modifier.fillMaxSize().background(Ink)) {
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.55f)
                .align(Alignment.TopCenter)
                .background(
                    Brush.radialGradient(
                        colors = listOf(Accent.copy(alpha = 0.08f), Color.Transparent),
                    ),
                ),
        )
        Box(
            modifier = Modifier
                .fillMaxWidth()
                .fillMaxHeight(0.55f)
                .align(Alignment.BottomCenter)
                .background(
                    Brush.radialGradient(
                        colors = listOf(WingRose.copy(alpha = 0.06f), Color.Transparent),
                    ),
                ),
        )
        content()
    }
}

/**
 * The row rule: a list's rows stand apart by one hairline in the
 * Garden's line tone — never by a bordered box around each row.
 * A row ends with this line; the next begins under it.
 */
@Composable
fun Hairline(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(LineTone),
    )
}

/**
 * A panel: flat solid surface, one hairline border, generous
 * padding, no shadow and no translucency, at the Garden's card
 * radius (20dp). Every screen that holds words holds them on this.
 */
@Composable
fun TabletPanel(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(20.dp),
        color = SurfaceTone,
        contentColor = TextPrimary,
        border = BorderStroke(1.dp, LineTone),
        shadowElevation = 0.dp,
    ) {
        Column(modifier = Modifier.padding(20.dp), content = content)
    }
}

/**
 * The Garden's primary action: a pill filled with the wing
 * gradient (sky \u2192 iris \u2192 rose \u2192 peach) carrying dark ink
 * words (#17102B, [OnAccent]). Material buttons take scheme
 * colours only, so the gradient rides as the button's own
 * background behind a transparent container. Every face's one
 * primary action wears this; secondary actions stay plain
 * Button / OutlinedButton.
 */
@Composable
fun GardenPrimaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    val pill = RoundedCornerShape(50)
    Button(
        onClick = onClick,
        enabled = enabled,
        shape = pill,
        colors = ButtonDefaults.buttonColors(
            containerColor = Color.Transparent,
            contentColor = OnAccent,
            disabledContainerColor = Color.Transparent,
            disabledContentColor = OnAccent.copy(alpha = 0.6f),
        ),
        elevation = ButtonDefaults.buttonElevation(
            defaultElevation = 0.dp,
            pressedElevation = 0.dp,
            focusedElevation = 0.dp,
            hoveredElevation = 0.dp,
            disabledElevation = 0.dp,
        ),
        modifier = modifier
            .clip(pill)
            .background(
                if (enabled) {
                    WingGradient
                } else {
                    Brush.linearGradient(listOf(SurfaceHighest, SurfaceHighest))
                },
            ),
        content = content,
    )
}
