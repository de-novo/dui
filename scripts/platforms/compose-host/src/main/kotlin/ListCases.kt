// The cases of the segmented list items: one item of a list whose items touch, at each place in
// it, with one line and with every piece it can hold.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.width
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.SegmentedListItem
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

private const val ICON = 24
private const val COUNT = 3
private const val ROW = 280

@Composable
private fun listStyle(index: Int, count: Int): Map<String, Any> {
    val at = Size(ROW.toFloat(), 56f)
    val shapes = ListItemDefaults.segmentedShapes(index, count)
    val colors = ListItemDefaults.segmentedColors().run {
        colors(
            "container" to containerColor, "content" to contentColor, "leading" to leadingContentColor,
            "trailing" to trailingContentColor, "overline" to overlineContentColor, "supporting" to supportingContentColor,
            "disabledContainer" to disabledContainerColor, "disabledContent" to disabledContentColor,
            "disabledLeading" to disabledLeadingContentColor, "disabledTrailing" to disabledTrailingContentColor,
            "disabledOverline" to disabledOverlineContentColor, "disabledSupporting" to disabledSupportingContentColor,
            "selectedContainer" to selectedContainerColor, "selectedContent" to selectedContentColor,
            "selectedLeading" to selectedLeadingContentColor, "selectedTrailing" to selectedTrailingContentColor,
            "selectedOverline" to selectedOverlineContentColor, "selectedSupporting" to selectedSupportingContentColor,
        )
    }
    return colors + mapOf(
        "corners" to mapOf(
            "rest" to corners(shapes.shape, at), "selected" to corners(shapes.selectedShape, at), "pressed" to corners(shapes.pressedShape, at),
            "focused" to corners(shapes.focusedShape, at), "hovered" to corners(shapes.hoveredShape, at),
        ),
        "gap" to number(ListItemDefaults.SegmentedGap.value),
    )
}

/** What a row holds beside its title: icons at both ends, a line above and a line below. */
private enum class Holds(val icons: Boolean = false, val words: Boolean = false, val overline: Boolean = false, val supporting: Boolean = false) {
    Title, Supporting(supporting = true), Overline(overline = true), Everything(icons = true, overline = true, supporting = true), Icons(icons = true), Two(icons = true, supporting = true), Words(words = true);

    fun pieces() = listOfNotNull(
        block(ICON).at("leading").takeIf { icons }, words("A").at("leading").takeIf { words }, words("Overline").at("overline").takeIf { overline }, words("Title").at("title"),
        words("Supporting").at("supporting-text").takeIf { supporting }, block(ICON).at("trailing").takeIf { icons }, words("9").at("trailing").takeIf { words },
    )

    /** What stands at one end of the row. */
    fun end(slot: String, word: String): (@Composable () -> Unit)? = if (icons) ({ Block(ICON, slot) }) else if (words) ({ Label(word) }) else null
}

private fun item(form: String?, index: Int, count: Int, states: List<List<String>>, holds: Holds = Holds.Title) = Spec(
    kind = "list-row",
    variant = "segmented",
    form = form,
    source = "SegmentedListItem",
    states = states,
    width = ROW,
    numbers = mapOf("index" to index, "count" to count),
    content = { holds.pieces() },
    style = { listStyle(index, count) },
    build = { now, interactions ->
        val piece = { on: Boolean, content: @Composable () -> Unit -> content.takeIf { on } }
        SegmentedListItem(
            selected = "selected" in now,
            onClick = ::noop,
            shapes = ListItemDefaults.segmentedShapes(index, count),
            modifier = Modifier.width(ROW.dp),
            enabled = "disabled" !in now,
            leadingContent = holds.end("leading", "A"),
            trailingContent = holds.end("trailing", "9"),
            overlineContent = piece(holds.overline) { Label("Overline") },
            supportingContent = piece(holds.supporting) { Label("Supporting") },
            interactionSource = interactions,
        ) { Label("Title") }
    },
)

/** A row that takes no press, whose lines decide how high it is and where its icons stand. */
private fun plain(form: String?, holds: Holds) = Spec(
    kind = "list-row",
    form = form,
    source = "ListItem",
    states = listOf(emptyList()),
    width = ROW,
    content = { holds.pieces() },
    style = {
        ListItemDefaults.colors().run {
            colors("container" to containerColor, "content" to headlineColor, "leading" to leadingIconColor, "trailing" to trailingIconColor, "overline" to overlineColor, "supporting" to supportingTextColor)
        }
    },
    build = { _, _ ->
        val piece = { on: Boolean, content: @Composable () -> Unit -> content.takeIf { on } }
        ListItem(
            headlineContent = { Label("Title") },
            modifier = Modifier.width(ROW.dp),
            overlineContent = piece(holds.overline) { Label("Overline") },
            supportingContent = piece(holds.supporting) { Label("Supporting") },
            leadingContent = holds.end("leading", "A"),
            trailingContent = holds.end("trailing", "9"),
        )
    },
)

private val interactive = listOf(emptyList(), listOf("selected"), listOf("disabled"), listOf("pressed"), listOf("hovered"), listOf("focused"), listOf("selected", "hovered"))

val listSpecs: List<Spec> = listOf(
    item(null, 1, COUNT, interactive),
    item("first", 0, COUNT, listOf(emptyList())),
    item("last", COUNT - 1, COUNT, listOf(emptyList())),
    item("only", 0, 1, listOf(emptyList())),
    item("supporting", 1, COUNT, listOf(emptyList()), Holds.Supporting),
    item("overline", 1, COUNT, listOf(emptyList()), Holds.Overline),
    item("full", 1, COUNT, listOf(emptyList(), listOf("selected"), listOf("disabled")), Holds.Everything),
    item("words", 1, COUNT, listOf(emptyList()), Holds.Words),
    plain(null, Holds.Title),
    plain("words", Holds.Words),
    plain("icons", Holds.Icons),
    plain("supporting", Holds.Two),
    plain("overline", Holds.Overline),
    plain("full", Holds.Everything),
)
