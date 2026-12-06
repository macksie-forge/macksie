package com.macksie.app.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Shapes
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * THE PROFESSIONAL PASS (run #14, 2026-12-06, founder's order: make
 * Macksie look like a professional product — the text boxes and the
 * colours named specifically). One token set, shared with the
 * website and the desktop so all three surfaces look like one
 * product:
 *
 *   background #FAFAF7 · panel #FFFFFF · ink #1D2521 ·
 *   muted #5C6862 · border #D8DED9 (inputs #C6CFC8) ·
 *   accent deep teal #0F6657 · brass #9A7B24 for tiny
 *   butterfly/Xu marks only · danger #B3261E · success #1E7B34.
 *   Dark: bg #0F1412 · surface #171E1A · ink #E9EDEA ·
 *   muted #9AA79E · border #2A332D · accent #3FA48F.
 *
 * NO gradients on chrome, NO pastel/candy fills. The butterfly's
 * own wing art (ButterflyAnchorSpec / ButterflyGrid) keeps its
 * canonical colours — that is the artwork, not the chrome, and
 * its stops are pinned by ButterflyAnchorTest.
 *
 * Canonical tokens stand first; the legacy names below them are
 * stable handles the faces already import, re-pointed at the
 * professional values so every screen lands in the new system
 * at once. Every string in the app is unchanged by this pass —
 * only the look moved.
 */
val Ink = Color(0xFFFAFAF7)            // app background
val SurfaceTone = Color(0xFFFFFFFF)    // panel / surface
val SurfaceRaised = Color(0xFFFFFFFF)  // raised surface
val SurfaceHighest = Color(0xFFF1F3F0) // highest surface / filled fields
val LineTone = Color(0xFFD8DED9)       // borders
val InputLine = Color(0xFFC6CFC8)      // input borders
val TextPrimary = Color(0xFF1D2521)    // primary text (the ink)
val TextSecondary = Color(0xFF5C6862)  // muted text
val TextTertiary = Color(0xFF8A958D)   // placeholder / quiet text
val Accent = Color(0xFF0F6657)         // the one accent: deep teal
val AccentBright = Color(0xFF0F6657)   // selected marks (the accent itself)
val AccentDeep = Color(0xFF0A4A3F)     // deep accent
val AccentContainer = Color(0xFFE3EDE9) // accent-tinted container (flat, pale-neutral)
val OnAccent = Color(0xFFFFFFFF)       // ink on the accent
val ErrorRed = Color(0xFFB3261E)       // errors + Dark Side explicit marking
val Success = Color(0xFF1E7B34)        // verified / healthy / online
val BrassMark = Color(0xFF9A7B24)      // brass: tiny butterfly/Xu marks only

// Dark-theme tokens (the app's dark scheme, below).
val DarkInk = Color(0xFF0F1412)
val DarkSurface = Color(0xFF171E1A)
val DarkText = Color(0xFFE9EDEA)
val DarkMuted = Color(0xFF9AA79E)
val DarkLine = Color(0xFF2A332D)
val DarkAccent = Color(0xFF3FA48F)

// ---- The wing gradient's stops ----
// ART ONLY: the butterfly's wings (ButterflyGrid) and the old
// primary-button dress read this brush. Chrome no longer wears
// it — GardenPrimaryButton is a flat accent fill now. The stops
// stay because the artwork's canonical stops are pinned.
val WingSky = Color(0xFF8FD0FF)
val WingRose = Color(0xFFF2A7C3)
val WingPeach = Color(0xFFFFC98A)

val WingGradient: Brush = Brush.linearGradient(
    colorStops = arrayOf(
        0f to WingSky,
        0.45f to Accent,
        0.8f to WingRose,
        1f to WingPeach,
    ),
)

// ---- Legacy handles, re-pointed ----
val Stone = Ink
val StoneRaised = SurfaceRaised
val StoneLine = LineTone
val Parchment = TextPrimary
val ParchmentDim = TextSecondary
val Brass = BrassMark                // tiny marks only (antennae, sockets)

val VoidBlack = Ink
val IndigoDeep = SurfaceTone
val NebulaCore = SurfaceTone
val GlassVioletTop = SurfaceHighest
val GlassVioletBottom = Ink
val VioletGlow = Accent
val VioletPale = TextSecondary       // hairlines, secondary marks → muted
val Starlight = TextPrimary
val GoldBright = Accent              // selection, the centre's marker → accent
val GoldPale = TextPrimary           // headings → ink
val GoldCore = Accent
val InkOnGold = OnAccent
val GlassPanel = SurfaceTone
val GlassLine = LineTone

private val MacksieLightColors = lightColorScheme(
    primary = Accent,
    onPrimary = OnAccent,
    primaryContainer = AccentContainer,
    onPrimaryContainer = AccentDeep,
    secondary = Accent,
    onSecondary = OnAccent,
    secondaryContainer = AccentContainer,
    onSecondaryContainer = AccentDeep,
    background = Ink,
    onBackground = TextPrimary,
    surface = SurfaceTone,
    onSurface = TextPrimary,
    surfaceVariant = SurfaceHighest,
    onSurfaceVariant = TextSecondary,
    outline = InputLine,
    outlineVariant = LineTone,
    error = ErrorRed,
    onError = OnAccent,
)

private val MacksieDarkColors = darkColorScheme(
    primary = DarkAccent,
    onPrimary = DarkInk,
    primaryContainer = DarkSurface,
    onPrimaryContainer = DarkText,
    secondary = DarkAccent,
    onSecondary = DarkInk,
    secondaryContainer = DarkSurface,
    onSecondaryContainer = DarkText,
    background = DarkInk,
    onBackground = DarkText,
    surface = DarkSurface,
    onSurface = DarkText,
    surfaceVariant = DarkSurface,
    onSurfaceVariant = DarkMuted,
    outline = DarkLine,
    outlineVariant = DarkLine,
    error = ErrorRed,
    onError = OnAccent,
)

/**
 * One type scale for the whole app (run #14): screen titles
 * 24sp/600, section heads 16sp/600, body 15sp at 1.5 line
 * height, small 13sp. No serif display face — the professional
 * system is one clean sans everywhere.
 */
private val MacksieTypography = Typography(
    headlineMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    headlineSmall = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    titleLarge = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    titleMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 16.sp, lineHeight = 24.sp,
    ),
    bodyLarge = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 23.sp,
    ),
    bodyMedium = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 23.sp,
    ),
    bodySmall = TextStyle(
        fontWeight = FontWeight.Normal, fontSize = 13.sp, lineHeight = 19.sp,
    ),
    labelLarge = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 14.sp, lineHeight = 20.sp,
    ),
    labelMedium = TextStyle(
        fontWeight = FontWeight.SemiBold, fontSize = 13.sp, lineHeight = 18.sp,
    ),
)

/** Radii (run #14): cards 10dp, inputs and buttons 6dp. */
private val MacksieShapes = Shapes(
    extraSmall = RoundedCornerShape(6.dp),
    small = RoundedCornerShape(6.dp),
    medium = RoundedCornerShape(10.dp),
    large = RoundedCornerShape(10.dp),
    extraLarge = RoundedCornerShape(10.dp),
)

@Composable
fun MacksieTheme(content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (isSystemInDarkTheme()) MacksieDarkColors else MacksieLightColors,
        typography = MacksieTypography,
        shapes = MacksieShapes,
        content = content,
    )
}

/**
 * The backdrop for any screen: the plain background token, flat.
 * (The old midnight glows are gone — no gradients on chrome.)
 */
@Composable
fun CosmicField(
    modifier: Modifier = Modifier,
    content: @Composable BoxScope.() -> Unit,
) {
    Box(
        modifier = modifier
            .fillMaxSize()
            .background(MaterialTheme.colorScheme.background),
        content = content,
    )
}

/** The row rule: rows stand apart by one hairline in the border tone. */
@Composable
fun Hairline(modifier: Modifier = Modifier) {
    Box(
        modifier = modifier
            .fillMaxWidth()
            .height(1.dp)
            .background(MaterialTheme.colorScheme.outlineVariant),
    )
}

/**
 * A panel: flat surface, one 1dp border, 10dp radius, minimal
 * elevation. Every screen that holds words holds them on this.
 */
@Composable
fun TabletPanel(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(10.dp),
        color = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shadowElevation = 0.dp,
    ) {
        Column(modifier = Modifier.padding(16.dp), content = content)
    }
}

/**
 * THE input (run #14 — the founder named the text boxes): every
 * text field in the app wears this one spec — surface
 * background, 1dp input border (#C6CFC8), 6dp radius, a label
 * in 13sp/600 ink, supporting/hint text in 13sp muted, the
 * focused border in the accent, an error in the danger red
 * with plain-words error text, placeholders in #8A958D.
 * Faces call this instead of a bare OutlinedTextField so no
 * one-off input styles remain.
 */
@Composable
fun MacksieTextField(
    value: String,
    onValueChange: (String) -> Unit,
    label: String,
    modifier: Modifier = Modifier,
    placeholder: String? = null,
    supportingText: String? = null,
    errorText: String? = null,
    enabled: Boolean = true,
    singleLine: Boolean = true,
    minLines: Int = 1,
    keyboardOptions: androidx.compose.foundation.text.KeyboardOptions =
        androidx.compose.foundation.text.KeyboardOptions.Default,
    visualTransformation: androidx.compose.ui.text.input.VisualTransformation =
        androidx.compose.ui.text.input.VisualTransformation.None,
) {
    OutlinedTextField(
        value = value,
        onValueChange = onValueChange,
        modifier = modifier.fillMaxWidth(),
        enabled = enabled,
        singleLine = singleLine,
        minLines = minLines,
        keyboardOptions = keyboardOptions,
        visualTransformation = visualTransformation,
        shape = RoundedCornerShape(6.dp),
        label = {
            Text(
                label,
                style = TextStyle(
                    fontWeight = FontWeight.SemiBold, fontSize = 13.sp, lineHeight = 18.sp,
                ),
            )
        },
        placeholder = placeholder?.let {
            { Text(it, color = TextTertiary) }
        },
        supportingText = {
            when {
                errorText != null -> Text(errorText, color = ErrorRed, fontSize = 13.sp)
                supportingText != null -> Text(
                    supportingText,
                    color = MaterialTheme.colorScheme.onSurfaceVariant,
                    fontSize = 13.sp,
                )
            }
        },
        isError = errorText != null,
        colors = OutlinedTextFieldDefaults.colors(
            focusedBorderColor = Accent,
            unfocusedBorderColor = InputLine,
            errorBorderColor = ErrorRed,
            focusedLabelColor = Accent,
            unfocusedLabelColor = TextPrimary,
            focusedContainerColor = SurfaceTone,
            unfocusedContainerColor = SurfaceTone,
            errorContainerColor = SurfaceTone,
            cursorColor = Accent,
        ),
    )
}

/** The professional card: surface, 1dp border, 10dp radius. */
@Composable
fun MacksieCard(
    modifier: Modifier = Modifier,
    content: @Composable ColumnScope.() -> Unit,
) = TabletPanel(modifier = modifier, content = content)

/** A badge (run #14): surface + 1dp border + ink text. No candy fills. */
@Composable
fun MacksieBadge(text: String, modifier: Modifier = Modifier) {
    Surface(
        modifier = modifier,
        shape = RoundedCornerShape(6.dp),
        color = MaterialTheme.colorScheme.surface,
        contentColor = MaterialTheme.colorScheme.onSurface,
        border = BorderStroke(1.dp, MaterialTheme.colorScheme.outlineVariant),
        shadowElevation = 0.dp,
    ) {
        Text(
            text,
            style = MaterialTheme.typography.bodySmall,
            modifier = Modifier.padding(horizontal = 8.dp, vertical = 4.dp),
        )
    }
}

/** The secondary action: surface fill, 1dp border, ink words, 6dp radius. */
@Composable
fun MacksieSecondaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    OutlinedButton(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(6.dp),
        border = BorderStroke(1.dp, InputLine),
        colors = ButtonDefaults.outlinedButtonColors(
            containerColor = SurfaceTone,
            contentColor = TextPrimary,
        ),
        modifier = modifier,
        content = content,
    )
}

/**
 * The primary action (run #14): a flat deep-teal fill with white
 * words, 6dp radius, 600-weight labels through the type scale.
 * (It wore the wing gradient before the professional pass;
 * the name stays because the faces call it by name.)
 */
@Composable
fun GardenPrimaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    Button(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(6.dp),
        colors = ButtonDefaults.buttonColors(
            containerColor = Accent,
            contentColor = OnAccent,
            disabledContainerColor = SurfaceHighest,
            disabledContentColor = TextSecondary,
        ),
        elevation = ButtonDefaults.buttonElevation(
            defaultElevation = 0.dp,
            pressedElevation = 0.dp,
            focusedElevation = 0.dp,
            hoveredElevation = 0.dp,
            disabledElevation = 0.dp,
        ),
        modifier = modifier,
        content = content,
    )
}
