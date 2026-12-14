package com.macksie.app.tv

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.scale
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.focus.onFocusChanged
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/**
 * The 10-foot kit. Every control on the TV face is one of these: a big
 * target, readable from the couch, with a focus state that cannot be missed
 * (a white ring, a lighter lavender fill, a small lift) and OK/Enter handled
 * by the same click. No touch assumptions; no hover.
 *
 * Purple law: #5E2B97 and lavenders, crisp black and white. No cool greens, no brass
 * here (brass lives only on the butterfly art).
 */
object TvColors {
    val Purple = Color(0xFF5E2B97)
    val PurpleFocused = Color(0xFF8B5CC8)
    val Lavender = Color(0xFFD9C8F0)
    val LavenderQuiet = Color(0xFFB4AAC6)
    val Panel = Color(0xFF1A0F2E)
    val Black = Color(0xFF000000)
    val White = Color(0xFFFFFFFF)
}

object TvType {
    /** Body copy: never below 22sp on the big screen. */
    val Body = TextStyle(fontSize = 24.sp, color = TvColors.White)
    val Quiet = TextStyle(fontSize = 22.sp, color = TvColors.LavenderQuiet)
    val Title = TextStyle(fontSize = 40.sp, fontWeight = FontWeight.SemiBold, color = TvColors.White)
    val Huge = TextStyle(fontSize = 56.sp, fontWeight = FontWeight.Bold, color = TvColors.White)
    const val MIN_SP = 22
}

/** A focusable, clickable surface with the TV focus state. */
@Composable
fun TvTarget(
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    requester: FocusRequester? = null,
    onFocused: (() -> Unit)? = null,
    content: @Composable (focused: Boolean) -> Unit,
) {
    var focused by remember { mutableStateOf(false) }
    val shape = RoundedCornerShape(16.dp)
    Box(
        modifier = modifier
            .let { if (requester != null) it.focusRequester(requester) else it }
            .onFocusChanged {
                focused = it.isFocused
                if (it.isFocused) onFocused?.invoke()
            }
            .scale(if (focused) 1.05f else 1f)
            .background(if (focused) TvColors.PurpleFocused else TvColors.Purple, shape)
            .border(
                if (focused) BorderStroke(5.dp, TvColors.White) else BorderStroke(2.dp, TvColors.Lavender),
                shape,
            )
            .clickable(interactionSource = remember { MutableInteractionSource() }, indication = null, onClick = onClick)
            .padding(horizontal = 28.dp, vertical = 18.dp),
        contentAlignment = Alignment.CenterStart,
    ) { content(focused) }
}

@Composable
fun TvButton(
    label: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    requester: FocusRequester? = null,
) {
    TvTarget(onClick = onClick, modifier = modifier, requester = requester) {
        Text(label, style = TvType.Body.copy(fontWeight = FontWeight.SemiBold))
    }
}
