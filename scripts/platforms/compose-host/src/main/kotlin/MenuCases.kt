// The cases of the grouped menus: a group of a menu at each place, with its label, and an item
// with a text at its end.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.width
import androidx.compose.material3.DropdownMenuGroup
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.DropdownMenuPopup
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.MenuDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

private const val WIDTH = 200
private const val ICON = 24

@Composable
private fun groupStyle(index: Int, count: Int): Map<String, Any> {
    val shapes = MenuDefaults.groupShape(index, count)
    return colors("container" to MenuDefaults.groupStandardContainerColor) + mapOf(
        "corners" to mapOf("rest" to corners(shapes.shape, Size(WIDTH.toFloat(), 120f))), "gap" to number(MenuDefaults.GroupSpacing.value),
    )
}

private fun group(form: String?, index: Int, count: Int) = Spec(
    kind = "menu-group",
    form = form,
    source = "DropdownMenuGroup",
    states = listOf(emptyList()),
    width = WIDTH,
    numbers = mapOf("index" to index, "count" to count),
    content = {
        listOf(inner("menu-label", content = listOf(words("Group")))) + inner("menu-item", content = listOf(words("Copy").at("label"), words("Ctrl C").at("shortcut")))
    },
    style = { groupStyle(index, count) },
    build = { _, _ ->
        DropdownMenuGroup(MenuDefaults.groupShape(index, count), Modifier.width(WIDTH.dp)) {
            MenuDefaults.DropdownMenuGroupLabel(Modifier.part("label")) { Label("Group") }
            DropdownMenuItem({ Label("Copy") }, ::noop, Modifier.part("item"), trailingIcon = { MenuDefaults.DropdownMenuItemTrailingLabel { Label("Ctrl C") } })
        }
    },
)

private val item = Spec(
    kind = "menu-item",
    source = "DropdownMenuItem",
    states = listOf(emptyList(), listOf("disabled")),
    width = WIDTH,
    content = { listOf(block(ICON).at("icon"), words("Copy").at("label"), words("Ctrl C").at("shortcut")) },
    style = {
        MenuDefaults.itemColors().run {
            colors(
                "text" to textColor, "leading" to leadingIconColor, "trailing" to trailingIconColor,
                "disabledText" to disabledTextColor, "disabledLeading" to disabledLeadingIconColor, "disabledTrailing" to disabledTrailingIconColor,
            )
        }
    },
    build = { now, interactions ->
        DropdownMenuItem(
            text = { Label("Copy") },
            onClick = ::noop,
            modifier = Modifier.width(WIDTH.dp),
            leadingIcon = { Block(ICON) },
            trailingIcon = { MenuDefaults.DropdownMenuItemTrailingLabel { Label("Ctrl C") } },
            enabled = "disabled" !in now,
            interactionSource = interactions,
        )
    },
)

/** A popup draws nothing around its groups. */
private val popup = Spec(
    kind = "menu",
    variant = "grouped",
    source = "DropdownMenuPopup",
    states = listOf(emptyList()),
    opened = "popup",
    described = true,
    content = { List(2) { inner("menu-group", content = listOf(inner("menu-item", content = listOf(words("Copy").at("label"))))) } },
    build = { _, _ ->
        FullScreen {
            DropdownMenuPopup(expanded = true, onDismissRequest = ::noop, modifier = Modifier.part("popup")) {
                for (index in 0..1) {
                    DropdownMenuGroup(MenuDefaults.groupShapes(), Modifier.part("group$index")) { DropdownMenuItem({ Label("Copy") }, ::noop, Modifier.part("item$index")) }
                }
            }
        }
    },
)

val menuSpecs: List<Spec> = listOf(popup, group("only", 0, 1), group("first", 0, 3), group("middle", 1, 3), group("last", 2, 3), item)
