// The cases of the floating action buttons: every size, the one that toggles a
// menu, and the menu itself. The ones of a floating toolbar are in ToolbarCases.kt.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ExtendedFloatingActionButton
import androidx.compose.material3.FloatingActionButton
import androidx.compose.material3.FloatingActionButtonDefaults
import androidx.compose.material3.FloatingActionButtonMenu
import androidx.compose.material3.FloatingActionButtonMenuItem
import androidx.compose.material3.Icon
import androidx.compose.material3.LargeExtendedFloatingActionButton
import androidx.compose.material3.LargeFloatingActionButton
import androidx.compose.material3.MediumExtendedFloatingActionButton
import androidx.compose.material3.MediumFloatingActionButton
import androidx.compose.material3.SmallExtendedFloatingActionButton
import androidx.compose.material3.SmallFloatingActionButton
import androidx.compose.material3.ToggleFloatingActionButton
import androidx.compose.material3.ToggleFloatingActionButtonDefaults
import androidx.compose.material3.ToggleFloatingActionButtonDefaults.animateIcon
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private const val ICON = 24
private val floatingStates = listOf(emptyList(), listOf("pressed"), listOf("hovered"), listOf("focused"))

/** A solid icon that fills its 24 dp grid, so that its size and color show. */
private val solid: ImageVector = ImageVector.Builder("solid", ICON.dp, ICON.dp, 24f, 24f).apply {
    addPath(PathParser().parsePathString("M0 0H24V24H0z").toNodes(), fill = SolidColor(Color.Black))
}.build()

@Composable
private fun floatingStyle(shape: Shape, height: Int): Map<String, Any> =
    colors("container" to FloatingActionButtonDefaults.containerColor) + mapOf("corner" to corner(shape, Size(height * 2f, height.toFloat())))

private fun icon(size: String?, source: String, icon: Int, height: Int, shape: @Composable () -> Shape, make: @Composable (MutableInteractionSource, @Composable () -> Unit) -> Unit) = Spec(
    kind = "floating-action-button",
    size = size,
    source = source,
    states = floatingStates,
    content = { listOf(block(icon)) },
    style = { floatingStyle(shape(), height) },
    build = { _, interactions -> make(interactions) { Block(icon) } },
)

private fun extended(size: String?, source: String, icon: Int, height: Int, shape: @Composable () -> Shape, make: @Composable (text: @Composable () -> Unit, icon: @Composable () -> Unit, MutableInteractionSource) -> Unit) = Spec(
    kind = "floating-action-button",
    size = size,
    form = "extended".takeIf { size == null },
    source = source,
    states = floatingStates,
    content = { listOf(block(icon).at("icon"), words("Write").at("label")) },
    style = { floatingStyle(shape(), height) },
    build = { _, interactions -> make({ Label("Write") }, { Block(icon) }, interactions) },
)

private val mediumIcon = FloatingActionButtonDefaults.MediumIconSize.value.toInt()
private val largeIcon = FloatingActionButtonDefaults.LargeIconSize.value.toInt()

private val sizes = listOf(
    icon(null, "FloatingActionButton", ICON, 56, { FloatingActionButtonDefaults.shape }) { source, content -> FloatingActionButton(::noop, interactionSource = source, content = content) },
    icon("small", "SmallFloatingActionButton", ICON, 40, { FloatingActionButtonDefaults.smallShape }) { source, content -> SmallFloatingActionButton(::noop, interactionSource = source, content = content) },
    icon("medium", "MediumFloatingActionButton", mediumIcon, 80, { FloatingActionButtonDefaults.mediumShape }) { source, content -> MediumFloatingActionButton(::noop, interactionSource = source, content = content) },
    icon("large", "LargeFloatingActionButton", largeIcon, 96, { FloatingActionButtonDefaults.largeShape }) { source, content -> LargeFloatingActionButton(::noop, interactionSource = source, content = content) },
    extended(null, "ExtendedFloatingActionButton", ICON, 56, { FloatingActionButtonDefaults.extendedFabShape }) { text, icon, source -> ExtendedFloatingActionButton(text, icon, ::noop, interactionSource = source) },
    extended("small-extended", "SmallExtendedFloatingActionButton", ICON, 56, { FloatingActionButtonDefaults.smallExtendedFabShape }) { text, icon, source ->
        SmallExtendedFloatingActionButton(text, icon, ::noop, interactionSource = source)
    },
    extended("medium-extended", "MediumExtendedFloatingActionButton", mediumIcon, 80, { FloatingActionButtonDefaults.mediumExtendedFabShape }) { text, icon, source ->
        MediumExtendedFloatingActionButton(text, icon, ::noop, interactionSource = source)
    },
    extended("large-extended", "LargeExtendedFloatingActionButton", largeIcon, 96, { FloatingActionButtonDefaults.largeExtendedFabShape }) { text, icon, source ->
        LargeExtendedFloatingActionButton(text, icon, ::noop, interactionSource = source)
    },
)

/** A toggle's colors and sizes at both ends of its animation. */
@Composable
private fun toggleStyle(): Map<String, Any> {
    val defaults = ToggleFloatingActionButtonDefaults
    val (container, icon) = defaults.containerColor() to defaults.iconColor()
    fun ends(of: (Float) -> Dp) = mapOf("unchecked" to number(of(0f).value), "checked" to number(of(1f).value))
    return colors("container" to container(0f), "checkedContainer" to container(1f), "icon" to icon(0f), "checkedIcon" to icon(1f)) + mapOf(
        "size" to ends(defaults.containerSize()),
        "corner" to ends(defaults.containerCornerRadius()),
        "iconSize" to ends(defaults.iconSize()),
    )
}

@Composable
private fun Toggle(checked: Boolean, modifier: Modifier = Modifier) {
    ToggleFloatingActionButton(checked, {}, modifier) {
        Icon(solid, null, with(ToggleFloatingActionButtonDefaults) { Modifier.part("block").animateIcon({ checkedProgress }) })
    }
}

/** The icon in the size `animateIcon` gives it, which an app adds to it. */
private fun toggleIcon(checked: Boolean) =
    block(ToggleFloatingActionButtonDefaults.iconSize()(if (checked) 1f else 0f).value.toInt())

private val toggle = Spec(
    kind = "floating-action-button",
    variant = "toggle",
    source = "ToggleFloatingActionButton",
    states = listOf(emptyList(), listOf("selected")),
    content = { listOf(toggleIcon("selected" in it)) },
    style = { toggleStyle() },
    build = { states, _ -> Toggle("selected" in states) },
)

private fun menu(variant: String?, alignment: Alignment.Horizontal) = Spec(
    kind = "floating-action-button-menu",
    variant = variant,
    source = "FloatingActionButtonMenu",
    states = listOf(emptyList(), listOf("expanded")),
    content = { listOf(
        inner("floating-action-button", "toggle", listOf("selected").filter { _ -> "expanded" in it }, listOf(toggleIcon("expanded" in it))).at("button"),
        inner("floating-action-button-menu-item", content = listOf(block(ICON).at("icon"), words("Reply").at("label"))),
        inner("floating-action-button-menu-item", content = listOf(block(ICON).at("icon"), words("Forward").at("label"))),
    ) },
    build = { states, _ ->
        val expanded = "expanded" in states
        FloatingActionButtonMenu(expanded, button = { Toggle(expanded, Modifier.part("button")) }, horizontalAlignment = alignment) {
            for (text in listOf("Reply", "Forward")) {
                FloatingActionButtonMenuItem(::noop, text = { Label(text) }, icon = { Block(ICON, "block$text") }, modifier = Modifier.part("item$text"))
            }
        }
    },
)

val floatingButtonSpecs: List<Spec> = sizes + toggle +
    listOf(menu(null, Alignment.End), menu("start", Alignment.Start), menu("center", Alignment.CenterHorizontally))
