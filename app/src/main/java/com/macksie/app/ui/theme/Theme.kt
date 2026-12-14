package com.macksie.app.ui.theme

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ColumnScope
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.defaultMinSize
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.KeyboardActions
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.Shapes
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.Typography
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.remember
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.collectIsFocusedAsState
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.VisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import com.macksie.app.R

/**
 * THE PROFESSIONAL PASS (run #14, 2026-12-06, founder's order: make
 * Macksie look like a professional product — the text boxes and the
 * colours named specifically). One token set, shared with the
 * website and the desktop so all three surfaces look like one
 * product:
 *
 *   background #FAFAF7 · panel #FFFFFF · ink #1D2521 ·
 *   muted #5C6862 · border #D8DED9 (inputs #C6CFC8) ·
 *   accent deep violet #5E2B97 (founder 2026-12-06: purple, not teal; wash #F3EEFA) · brass #9A7B24 for tiny
 *   butterfly/Xu marks only · danger #B3261E · success #1E7B34.
 *   Dark: bg #0F1412 · surface #171E1A · ink #EFEBF5 ·
 *   muted #9AA79E · border #2A332D · accent #A98BE0 ·
 *   danger #F2837B (the light red is 2.6:1 on the dark ground).
 *
 * NO gradients on chrome, NO pastel/candy fills. The butterfly's
 * own wing art (ButterflyAnchorSpec / ButterflyGrid) keeps its
 * canonical colours — that is the artwork, not the chrome, and
 * its stops are pinned by ButterflyAnchorTest.
 *
 * RUN #17 (the appearance run): the token names the faces import
 * are now THEME-AWARE getters that read the live colour scheme,
 * so a phone in dark mode gets dark-scheme text on dark grounds
 * instead of fixed light-theme ink (which measured ~1.1:1 —
 * invisible). Names and values in light mode are unchanged.
 * Spots that need a colour outside composition must read it in
 * a composable and pass it in.
 */

// ---- Fixed values (the same in both themes, or art) ----
val TextTertiary = Color(0xFF7B7587)   // placeholder / quiet text (reads on both grounds)
val AccentDeep = Color(0xFF3B1A66)     // deep accent marks
val Success = Color(0xFF1E7B34)        // verified / healthy / online
val BrassMark = Color(0xFF9A7B24)
/** The same fixed brass under its long-standing name (art code). */
val Brass: Color = BrassMark      // brass: tiny butterfly/Xu marks only
val DisabledFill = Color(0xFFEFEBF5)   // disabled control fill (pro.css)
val DisabledText = Color(0xFF7B7587)   // disabled control text (pro.css)
val DisabledFieldFill = Color(0xFFF7F4FB)

// Dark-theme tokens (the app's dark scheme, below).
val DarkInk = Color(0xFF050308)
val DarkSurface = Color(0xFF120A1F)
val DarkText = Color(0xFFF4EFFB)
val DarkMuted = Color(0xFFB4AAC6)
val DarkLine = Color(0xFF2E2340)
val DarkAccent = Color(0xFFA98BE0)
val DarkError = Color(0xFFF2837B)

// ---- Theme-aware tokens (run #17): read the live scheme ----
val Ink: Color
    @Composable get() = MaterialTheme.colorScheme.background
val SurfaceTone: Color
    @Composable get() = MaterialTheme.colorScheme.surface
val SurfaceRaised: Color
    @Composable get() = MaterialTheme.colorScheme.surface
val SurfaceHighest: Color
    @Composable get() = MaterialTheme.colorScheme.surfaceVariant
val LineTone: Color
    @Composable get() = MaterialTheme.colorScheme.outlineVariant
val InputLine: Color
    @Composable get() = MaterialTheme.colorScheme.outline
val TextPrimary: Color
    @Composable get() = MaterialTheme.colorScheme.onSurface
val TextSecondary: Color
    @Composable get() = MaterialTheme.colorScheme.onSurfaceVariant
val Accent: Color
    @Composable get() = MaterialTheme.colorScheme.primary
val AccentBright: Color
    @Composable get() = MaterialTheme.colorScheme.primary
val AccentContainer: Color
    @Composable get() = MaterialTheme.colorScheme.primaryContainer
val OnAccent: Color
    @Composable get() = MaterialTheme.colorScheme.onPrimary
val ErrorRed: Color
    @Composable get() = MaterialTheme.colorScheme.error

// ---- The wing gradient's stops ----
// ART ONLY: the butterfly's wings (ButterflyGrid) read this brush.
// Chrome no longer wears it — MacksieButton is a flat accent fill.
// The stops stay because the artwork's canonical stops are pinned.
val WingSky = Color(0xFF8FD0FF)
val WingRose = Color(0xFFF2A7C3)
val WingPeach = Color(0xFFFFC98A)

val WingGradient: Brush
    @Composable get() = Brush.linearGradient(
        colorStops = arrayOf(
            0f to WingSky,
            0.45f to Accent,
            0.8f to WingRose,
            1f to WingPeach,
        ),
    )

// ---- Legacy handles, re-pointed (all theme-aware now) ----
val Stone: Color
    @Composable get() = Ink
val StoneRaised: Color
    @Composable get() = SurfaceRaised
val StoneLine: Color
    @Composable get() = LineTone
val Parchment: Color
    @Composable get() = TextPrimary
val ParchmentDim: Color
    @Composable get() = TextSecondary

val VoidBlack: Color
    @Composable get() = Ink
val IndigoDeep: Color
    @Composable get() = SurfaceTone
val NebulaCore: Color
    @Composable get() = SurfaceTone
val GlassVioletTop: Color
    @Composable get() = SurfaceHighest
val GlassVioletBottom: Color
    @Composable get() = Ink
val VioletGlow: Color
    @Composable get() = Accent
val VioletPale: Color
    @Composable get() = TextSecondary       // hairlines, secondary marks → muted
val Starlight: Color
    @Composable get() = TextPrimary
val GoldBright: Color
    @Composable get() = Accent              // selection, the centre's marker → accent
val GoldPale: Color
    @Composable get() = TextPrimary           // headings → ink
val GoldCore: Color
    @Composable get() = Accent
val InkOnGold: Color
    @Composable get() = OnAccent
val GlassPanel: Color
    @Composable get() = SurfaceTone
val GlassLine: Color
    @Composable get() = LineTone

private val MacksieLightColors = lightColorScheme(
    primary = Color(0xFF5E2B97),
    onPrimary = Color(0xFFFFFFFF),
    primaryContainer = Color(0xFFF5F0FC),
    onPrimaryContainer = Color(0xFF3B1A66),
    secondary = Color(0xFF5E2B97),
    onSecondary = Color(0xFFFFFFFF),
    secondaryContainer = Color(0xFFF5F0FC),
    onSecondaryContainer = Color(0xFF3B1A66),
    background = Color(0xFFFFFFFF),
    onBackground = Color(0xFF0A0A10),
    surface = Color(0xFFFFFFFF),
    onSurface = Color(0xFF0A0A10),
    surfaceVariant = Color(0xFFF5F2FA),
    onSurfaceVariant = Color(0xFF54505F),
    outline = Color(0xFFCFC5DF),
    outlineVariant = Color(0xFFE8E3F0),
    error = Color(0xFFB3261E),
    onError = Color(0xFFFFFFFF),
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
    error = DarkError,
    onError = DarkInk,
)

/**
 * Inter (run #17): the same typeface the website and desktop use,
 * bundled as static weights cut from the Inter variable font, so
 * the phone stops falling back to the system font.
 */
val InterFamily = FontFamily(
    Font(R.font.inter_regular, FontWeight.Normal),
    Font(R.font.inter_medium, FontWeight.Medium),
    Font(R.font.inter_semibold, FontWeight.SemiBold),
    Font(R.font.inter_bold, FontWeight.Bold),
)

/** Numbers that line up in columns (Bank, Fair, Ledger): tabular figures. */
val NumberStyle = TextStyle(
    fontFamily = InterFamily,
    fontFeatureSettings = "tnum",
    fontWeight = FontWeight.Normal,
    fontSize = 15.sp,
    lineHeight = 23.sp,
)

/**
 * One type scale for the whole app (run #14): screen titles
 * 24sp/600, section heads 16sp/600, body 15sp at 1.5 line
 * height, small 13sp. Inter everywhere (run #17).
 */
private val MacksieTypography = Typography(
    headlineMedium = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    headlineSmall = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    titleLarge = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.SemiBold, fontSize = 24.sp, lineHeight = 32.sp,
    ),
    titleMedium = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.SemiBold, fontSize = 16.sp, lineHeight = 24.sp,
    ),
    bodyLarge = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 23.sp,
    ),
    bodyMedium = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.Normal, fontSize = 15.sp, lineHeight = 23.sp,
    ),
    bodySmall = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.Normal, fontSize = 13.sp, lineHeight = 19.sp,
    ),
    labelLarge = TextStyle(
        fontFamily = InterFamily,
        fontWeight = FontWeight.SemiBold, fontSize = 14.sp, lineHeight = 20.sp,
    ),
    labelMedium = TextStyle(
        fontFamily = InterFamily,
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

/** The one spacing scale (pro.css): 4 · 8 · 12 · 16 · 24 · 40. */
object Space {
    val s1 = 4.dp
    val s2 = 8.dp
    val s3 = 12.dp
    val s4 = 16.dp
    val s5 = 24.dp
    val s6 = 40.dp
}

@Composable
fun MacksieTheme(forceDark: Boolean = false, content: @Composable () -> Unit) {
    MaterialTheme(
        colorScheme = if (forceDark || isSystemInDarkTheme()) MacksieDarkColors else MacksieLightColors,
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
 * THE input (run #14 — the founder named the text boxes; run #17
 * puts it on the website's exact standard): the label stands
 * ABOVE the box in 13sp/600 ink with 6dp under it, the box is
 * panel-white with a 1dp input border (#C6CFC8) and 6dp radius,
 * focus adds the accent border plus a soft 3px ring at 22%, the
 * hint sits BELOW the box in 13sp muted, and an error replaces
 * the hint in plain words in the danger red while the border and
 * ring turn red. Faces call this instead of a bare
 * OutlinedTextField so no one-off input styles remain.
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
    readOnly: Boolean = false,
    singleLine: Boolean = true,
    maxLines: Int = Int.MAX_VALUE,
    minLines: Int = 1,
    keyboardOptions: KeyboardOptions = KeyboardOptions.Default,
    keyboardActions: KeyboardActions = KeyboardActions.Default,
    visualTransformation: VisualTransformation = VisualTransformation.None,
    leadingIcon: (@Composable () -> Unit)? = null,
    trailingIcon: (@Composable () -> Unit)? = null,
    interactionSource: MutableInteractionSource? = null,
) {
    val source = interactionSource ?: remember { MutableInteractionSource() }
    val focused by source.collectIsFocusedAsState()
    val isError = errorText != null
    val ring = when {
        isError && focused -> ErrorRed.copy(alpha = 0.18f)
        focused -> Accent.copy(alpha = 0.22f)
        else -> Color.Transparent
    }
    Column(modifier = modifier) {
        Text(
            label,
            style = MaterialTheme.typography.labelMedium,
            color = MaterialTheme.colorScheme.onSurface,
        )
        Spacer(Modifier.height(8.dp))
        Box(Modifier.border(3.dp, ring, RoundedCornerShape(9.dp))) {
            OutlinedTextField(
                value = value,
                onValueChange = onValueChange,
                modifier = Modifier.fillMaxWidth(),
                enabled = enabled,
                readOnly = readOnly,
                singleLine = singleLine,
                maxLines = maxLines,
                minLines = minLines,
                keyboardOptions = keyboardOptions,
                keyboardActions = keyboardActions,
                visualTransformation = visualTransformation,
                leadingIcon = leadingIcon,
                trailingIcon = trailingIcon,
                interactionSource = source,
                shape = RoundedCornerShape(6.dp),
                placeholder = placeholder?.let {
                    { Text(it, color = TextTertiary) }
                },
                isError = isError,
                colors = OutlinedTextFieldDefaults.colors(
                    focusedBorderColor = Accent,
                    unfocusedBorderColor = InputLine,
                    disabledBorderColor = LineTone,
                    errorBorderColor = ErrorRed,
                    focusedContainerColor = SurfaceTone,
                    unfocusedContainerColor = SurfaceTone,
                    disabledContainerColor = DisabledFieldFill,
                    errorContainerColor = SurfaceTone,
                    focusedTextColor = TextPrimary,
                    unfocusedTextColor = TextPrimary,
                    disabledTextColor = DisabledText,
                    errorTextColor = TextPrimary,
                    cursorColor = Accent,
                ),
            )
        }
        when {
            isError -> Text(
                errorText!!,
                color = ErrorRed,
                fontSize = 13.sp,
                modifier = Modifier.padding(top = 4.dp),
            )
            supportingText != null -> Text(
                supportingText,
                color = MaterialTheme.colorScheme.onSurfaceVariant,
                fontSize = 13.sp,
                modifier = Modifier.padding(top = 4.dp),
            )
        }
    }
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

/**
 * THE primary action (run #17): a flat deep-violet fill with white
 * words, 6dp radius, at least 44dp tall, 18×10 padding, no
 * elevation, and the pro.css disabled dress (#EFEBF5 fill,
 * #7A857E words). Every button in the app wears this (or the
 * secondary / text dress below) so no Material pills remain.
 */
@Composable
fun MacksieButton(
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
            disabledContainerColor = DisabledFill,
            disabledContentColor = DisabledText,
        ),
        elevation = ButtonDefaults.buttonElevation(
            defaultElevation = 0.dp,
            pressedElevation = 0.dp,
            focusedElevation = 0.dp,
            hoveredElevation = 0.dp,
            disabledElevation = 0.dp,
        ),
        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 10.dp),
        modifier = modifier.defaultMinSize(minHeight = 44.dp),
        content = content,
    )
}

/** The old name, kept working: the primary action is MacksieButton now. */
@Composable
fun GardenPrimaryButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) = MacksieButton(onClick = onClick, modifier = modifier, enabled = enabled, content = content)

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
        border = BorderStroke(1.dp, if (enabled) InputLine else LineTone),
        colors = ButtonDefaults.outlinedButtonColors(
            containerColor = SurfaceTone,
            contentColor = TextPrimary,
            disabledContainerColor = DisabledFieldFill,
            disabledContentColor = DisabledText,
        ),
        contentPadding = PaddingValues(horizontal = 18.dp, vertical = 10.dp),
        modifier = modifier.defaultMinSize(minHeight = 44.dp),
        content = content,
    )
}

/** The quiet action: accent words, no fill, same 44dp height. */
@Composable
fun MacksieTextButton(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    content: @Composable RowScope.() -> Unit,
) {
    TextButton(
        onClick = onClick,
        enabled = enabled,
        shape = RoundedCornerShape(6.dp),
        colors = ButtonDefaults.textButtonColors(
            contentColor = Accent,
            disabledContentColor = DisabledText,
        ),
        contentPadding = PaddingValues(horizontal = 12.dp, vertical = 10.dp),
        modifier = modifier.defaultMinSize(minHeight = 44.dp),
        content = content,
    )
}
