// The cases of the floating toolbars, with and without the floating action button that belongs
// to them, and that button alone, in the room a toolbar gives it: it fills whatever room it has.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.size
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FloatingToolbarColors
import androidx.compose.material3.FloatingToolbarDefaults
import androidx.compose.material3.HorizontalFloatingToolbar
import androidx.compose.material3.VerticalFloatingToolbar
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

private const val ICON = 24

/** The room a floating toolbar gives its floating action button. */
private const val FAB = 56

@Composable
private fun toolbarStyle(fab: Boolean): Map<String, Any> = FloatingToolbarDefaults.standardFloatingToolbarColors().run {
    colors("container" to toolbarContainerColor, "content" to toolbarContentColor)
} + mapOf(
    "elevation" to number((if (fab) FloatingToolbarDefaults.ContainerExpandedElevationWithFab else FloatingToolbarDefaults.ContainerExpandedElevation).value),
)

private val items = listOf(block(ICON), block(ICON))

@Composable
private fun Items() {
    Block(ICON, "first")
    Block(ICON, "second")
}

private fun toolbar(vertical: Boolean, fab: Boolean) = Spec(
    kind = "toolbar",
    variant = if (vertical) "floating-vertical" else "floating",
    form = "fab".takeIf { fab },
    source = if (vertical) "VerticalFloatingToolbar" else "HorizontalFloatingToolbar",
    states = listOf(emptyList(), listOf("expanded")),
    content = { items + listOfNotNull(inner("floating-action-button", "standard", content = listOf(block(ICON))).at("action").takeIf { fab }) },
    style = { toolbarStyle(fab) },
    build = { states, _ ->
        val expanded = "expanded" in states
        val action = @Composable { FloatingToolbarDefaults.StandardFloatingActionButton(::noop, Modifier.part("fab")) { Block(ICON, "fabIcon") } }
        when {
            vertical && fab -> VerticalFloatingToolbar(expanded, action) { Items() }
            vertical -> VerticalFloatingToolbar(expanded) { Items() }
            fab -> HorizontalFloatingToolbar(expanded, action) { Items() }
            else -> HorizontalFloatingToolbar(expanded) { Items() }
        }
    },
)

private fun action(variant: String, source: String, colors: @Composable () -> FloatingToolbarColors, make: @Composable (Modifier, MutableInteractionSource, @Composable () -> Unit) -> Unit) = Spec(
    kind = "floating-action-button",
    variant = variant,
    source = source,
    states = listOf(emptyList(), listOf("pressed")),
    content = { listOf(block(ICON)) },
    style = { colors().run { colors("container" to fabContainerColor, "content" to fabContentColor) } },
    build = { _, interactions -> make(Modifier.size(FAB.dp), interactions) { Block(ICON) } },
)

private val actions = listOf(
    action("standard", "FloatingToolbarDefaults.StandardFloatingActionButton", { FloatingToolbarDefaults.standardFloatingToolbarColors() }) { modifier, source, content ->
        FloatingToolbarDefaults.StandardFloatingActionButton(::noop, modifier, interactionSource = source, content = content)
    },
    action("vibrant", "FloatingToolbarDefaults.VibrantFloatingActionButton", { FloatingToolbarDefaults.vibrantFloatingToolbarColors() }) { modifier, source, content ->
        FloatingToolbarDefaults.VibrantFloatingActionButton(::noop, modifier, interactionSource = source, content = content)
    },
)

val toolbarSpecs: List<Spec> = actions + listOf(false, true).flatMap { vertical -> listOf(false, true).map { fab -> toolbar(vertical, fab) } }
