// The cases of what lies over a screen: the rich tooltip and the scrim.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.BoxScope
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.RichTooltip
import androidx.compose.material3.Scrim
import androidx.compose.material3.ScrimDefaults
import androidx.compose.material3.TextButton
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.TooltipScope
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.IntRect
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.window.PopupPositionProvider

/** A room as large as the screen, for what covers it. */
@Composable
fun FullScreen(content: @Composable BoxScope.() -> Unit) = Box(Modifier.fillMaxSize(), content = content)

/** Puts a tooltip exactly over the room it belongs to. */
private object Over : PopupPositionProvider {
    override fun calculatePosition(anchorBounds: IntRect, windowSize: IntSize, layoutDirection: LayoutDirection, popupContentSize: IntSize) = anchorBounds.topLeft
}

/** A visible tooltip, and under it a room of its size, which the host takes as the control's. */
@Composable
private fun Shown(tooltip: @Composable TooltipScope.(Modifier) -> Unit) {
    var size by remember { mutableStateOf(IntSize.Zero) }
    val state = rememberTooltipState(initialIsVisible = true, isPersistent = true)
    TooltipBox(Over, { tooltip(Modifier.onSizeChanged { size = it }) }, state) {
        Box(with(LocalDensity.current) { Modifier.size(size.width.toDp(), size.height.toDp()) })
    }
}

private fun tooltip(title: Boolean, action: Boolean) = Spec(
    kind = "tooltip",
    variant = "rich",
    form = listOfNotNull("title".takeIf { title }, "action".takeIf { action }).joinToString("-").ifEmpty { null },
    source = "RichTooltip",
    states = listOf(emptyList()),
    content = {
        listOfNotNull(words("Title").at("title").takeIf { title }, words("Supporting text").at("text"), inner("button", "text", content = listOf(words("Learn"))).at("action").takeIf { action })
    },
    style = {
        TooltipDefaults.richTooltipColors().run {
            colors("container" to containerColor, "content" to contentColor, "title" to titleContentColor, "action" to actionContentColor)
        } + mapOf("corner" to corner(TooltipDefaults.richTooltipContainerShape, Size(200f, 80f)), "maxWidth" to number(TooltipDefaults.richTooltipMaxWidth.value))
    },
    build = { _, _ ->
        Shown { modifier ->
            RichTooltip(
                modifier,
                title = if (title) ({ Label("Title") }) else null,
                action = if (action) ({ TextButton(::noop, Modifier.part("action")) { Label("Learn") } }) else null,
            ) { Label("Supporting text") }
        }
    },
)

private val scrim = Spec(
    kind = "scrim",
    source = "Scrim",
    states = listOf(emptyList()),
    screen = Screen(width = 120, height = 80, margin = 0),
    style = { colors("container" to ScrimDefaults.color) },
    build = { _, _ -> FullScreen { Scrim(contentDescription = null) } },
)

val overlaySpecs: List<Spec> = listOf(tooltip(false, false), tooltip(true, false), tooltip(false, true), tooltip(true, true), scrim)
