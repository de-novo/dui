// The cases of the expressive navigation bars and rails: the short bar with its icons above or
// beside the labels, and the wide rail, collapsed and expanded.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ModalWideNavigationRail
import androidx.compose.material3.NavigationItemColors
import androidx.compose.material3.NavigationItemIconPosition
import androidx.compose.material3.ShortNavigationBar
import androidx.compose.material3.ShortNavigationBarArrangement
import androidx.compose.material3.ShortNavigationBarDefaults
import androidx.compose.material3.ShortNavigationBarItem
import androidx.compose.material3.ShortNavigationBarItemDefaults
import androidx.compose.material3.WideNavigationRail
import androidx.compose.material3.WideNavigationRailDefaults
import androidx.compose.material3.WideNavigationRailItem
import androidx.compose.material3.WideNavigationRailItemDefaults
import androidx.compose.material3.WideNavigationRailValue
import androidx.compose.material3.rememberWideNavigationRailState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

private const val ICON = 24
private const val BAR = 320
private val names = listOf("Home", "Search", "Saved")
private val itemStates = listOf(emptyList(), listOf("selected"), listOf("disabled"), listOf("selected", "pressed"), listOf("pressed"), listOf("hovered"), listOf("focused"))

private fun itemStyle(item: NavigationItemColors): Map<String, Any> = item.run {
    colors(
        "selectedIcon" to selectedIconColor, "selectedLabelTop" to selectedTextColorTopIconPosition,
        "selectedLabelStart" to selectedTextColorStartIconPosition, "selectedIndicator" to selectedIndicatorColor,
        "icon" to unselectedIconColor, "label" to unselectedTextColor, "disabledIcon" to disabledIconColor, "disabledLabel" to disabledTextColor,
    )
}

private fun pieces(name: String) = listOf(block(ICON).at("icon"), words(name).at("label"))

private fun barItem(start: Boolean) = Spec(
    kind = "tab-bar-item",
    variant = if (start) "short-start" else "short",
    source = "ShortNavigationBarItem",
    states = itemStates,
    content = { pieces("Home") },
    style = { itemStyle(ShortNavigationBarItemDefaults.colors()) },
    build = { now, interactions ->
        ShortNavigationBarItem(
            selected = "selected" in now,
            onClick = ::noop,
            icon = { Block(ICON) },
            label = { Label("Home") },
            enabled = "disabled" !in now,
            iconPosition = if (start) NavigationItemIconPosition.Start else NavigationItemIconPosition.Top,
            interactionSource = interactions,
        )
    },
)

private fun bar(form: String?, width: Int, names: List<String>) = Spec(
    kind = "tab-bar",
    variant = "short",
    form = form,
    source = if (form == null) "ShortNavigationBar" else "ShortNavigationBar(arrangement = Centered)",
    states = listOf(emptyList()),
    width = width,
    numbers = if (form == null) emptyMap() else mapOf("centered" to 1),
    content = { names.mapIndexed { index, name -> inner("tab-bar-item", "short", listOf("selected").filter { index == 0 }, pieces(name)) } },
    style = { colors("container" to ShortNavigationBarDefaults.containerColor, "content" to ShortNavigationBarDefaults.contentColor) },
    build = { _, _ ->
        // The room gives the width: a width of the bar's own would be the least of each item too.
        Box(Modifier.width(width.dp)) {
            ShortNavigationBar(arrangement = if (form == null) ShortNavigationBarDefaults.arrangement else ShortNavigationBarArrangement.Centered) {
                names.forEachIndexed { index, name ->
                    ShortNavigationBarItem(index == 0, ::noop, { Block(ICON, "block$name") }, { Label(name) }, Modifier.part("item$name"))
                }
            }
        }
    },
)

private val railItem = Spec(
    kind = "navigation-rail-item",
    variant = "wide",
    source = "WideNavigationRailItem",
    states = itemStates + itemStates.map { listOf("expanded") + it },
    content = { pieces("Home") },
    style = { itemStyle(WideNavigationRailItemDefaults.colors()) },
    build = { now, interactions ->
        WideNavigationRailItem(
            selected = "selected" in now,
            onClick = ::noop,
            icon = { Block(ICON) },
            label = { Label("Home") },
            enabled = "disabled" !in now,
            railExpanded = "expanded" in now,
            interactionSource = interactions,
        )
    },
)

@Composable
private fun railStyle(): Map<String, Any> {
    val defaults = WideNavigationRailDefaults
    val at = Size(220f, 400f)
    return defaults.colors().run {
        colors("container" to containerColor, "content" to contentColor, "modalContainer" to modalContainerColor, "modalContent" to modalContentColor, "modalScrim" to modalScrimColor)
    } + mapOf("corners" to mapOf("rest" to corners(defaults.shape, at), "modalCollapsed" to corners(defaults.modalCollapsedShape, at), "modalExpanded" to corners(defaults.modalExpandedShape, at)))
}

@Composable
private fun RailItems(expanded: Boolean) {
    names.forEachIndexed { index, name ->
        WideNavigationRailItem(index == 0, ::noop, { Block(ICON, "block$name") }, { Label(name) }, railExpanded = expanded, modifier = Modifier.part("item$name"))
    }
}

/** The screen a rail stands in: an expanded modal rail and its scrim cover all of it. */
private val railScreen = Screen(width = 360, height = 480, margin = 0)

/** A rail that covers the screen's height, with a header and three items. */
private fun rail(modal: Boolean) = Spec(
    kind = "navigation-rail",
    variant = if (modal) "wide-modal" else "wide",
    source = if (modal) "ModalWideNavigationRail" else "WideNavigationRail",
    states = listOf(emptyList(), listOf("expanded")),
    screen = railScreen,
    content = { now ->
        listOf(block(ICON).at("header")) + names.mapIndexed { index, name ->
            inner("navigation-rail-item", "wide", listOf("expanded").filter { it in now } + listOf("selected").filter { index == 0 }, pieces(name))
        }
    },
    style = { railStyle() },
    build = { now, _ ->
        val expanded = "expanded" in now
        val state = rememberWideNavigationRailState(if (expanded) WideNavigationRailValue.Expanded else WideNavigationRailValue.Collapsed)
        val header = @Composable { Block(ICON, "header") }
        Box(Modifier.fillMaxSize()) {
            if (modal) ModalWideNavigationRail(Modifier.part("rail"), state, header = header) { RailItems(expanded) }
            else WideNavigationRail(Modifier.part("rail"), state, header = header) { RailItems(expanded) }
        }
    },
)

val navigationSpecs: List<Spec> = listOf(false, true).flatMap { listOf(barItem(it), rail(it)) } +
    railItem +
    listOf(bar(null, BAR, names), bar("centered", 600, names), bar("centered-four", 480, names + "Files"))
