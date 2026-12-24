// The cases of the icon buttons: a plain one, which takes the content color around it, and
// those with a container or an outline.
import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.FilledIconButton
import androidx.compose.material3.FilledTonalIconButton
import androidx.compose.material3.IconButton
import androidx.compose.material3.IconButtonColors
import androidx.compose.material3.IconButtonDefaults
import androidx.compose.material3.OutlinedIconButton
import androidx.compose.runtime.Composable

private const val ICON = 24

private fun style(colors: IconButtonColors, border: BorderStroke?): Map<String, Any> = colors.run {
    colors("container" to containerColor, "content" to contentColor, "disabledContainer" to disabledContainerColor, "disabledContent" to disabledContentColor)
} + if (border == null) emptyMap() else mapOf("border" to border(border))

private fun iconButton(
    variant: String?,
    source: String,
    colors: @Composable () -> IconButtonColors,
    border: @Composable (enabled: Boolean) -> BorderStroke? = { null },
    make: @Composable (enabled: Boolean, source: MutableInteractionSource, content: @Composable () -> Unit) -> Unit,
) = Spec(
    kind = "icon-button",
    variant = variant,
    source = source,
    states = buttonStates,
    content = { listOf(block(ICON)) },
    style = { style(colors(), border("disabled" !in it)) },
    build = { states, interactions -> make("disabled" !in states, interactions) { Block(ICON) } },
)

val iconButtonSpecs: List<Spec> = listOf(
    iconButton(null, "IconButton", { IconButtonDefaults.iconButtonColors() }) { enabled, source, content ->
        IconButton(::noop, enabled = enabled, interactionSource = source) { content() }
    },
    iconButton("filled", "FilledIconButton", { IconButtonDefaults.filledIconButtonColors() }) { enabled, source, content ->
        FilledIconButton(::noop, enabled = enabled, interactionSource = source) { content() }
    },
    iconButton("tonal", "FilledTonalIconButton", { IconButtonDefaults.filledTonalIconButtonColors() }) { enabled, source, content ->
        FilledTonalIconButton(::noop, enabled = enabled, interactionSource = source) { content() }
    },
    iconButton("outlined", "OutlinedIconButton", { IconButtonDefaults.outlinedIconButtonColors() }, { IconButtonDefaults.outlinedIconButtonBorder(it) }) { enabled, source, content ->
        OutlinedIconButton(::noop, enabled = enabled, interactionSource = source) { content() }
    },
)
