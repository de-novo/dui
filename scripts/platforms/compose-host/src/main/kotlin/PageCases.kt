// The cases of what divides a page: the handle between two panes, the row of items around a
// large one, and the places a field's label can take.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldLabelPosition
import androidx.compose.material3.VerticalDragHandle
import androidx.compose.material3.VerticalDragHandleDefaults
import androidx.compose.material3.carousel.CarouselItemScope
import androidx.compose.material3.carousel.CarouselState
import androidx.compose.material3.carousel.HorizontalCenteredHeroCarousel
import androidx.compose.material3.carousel.HorizontalMultiBrowseCarousel
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

private const val CARDS = 5
private const val CARD = 160

private val handle = Spec(
    kind = "pane-divider",
    source = "VerticalDragHandle",
    pointer = true,
    states = listOf(emptyList(), listOf("pressed")),
    style = {
        val defaults = VerticalDragHandleDefaults
        val (shapes, sizes) = defaults.shapes() to defaults.sizes()
        defaults.colors().run { colors("container" to color, "pressed" to pressedColor, "dragged" to draggedColor) } + mapOf(
            "corner" to mapOf("rest" to corner(shapes.shape, Size(sizes.size.width.value, sizes.size.height.value)), "pressed" to corner(shapes.pressedShape, Size(sizes.pressedSize.width.value, sizes.pressedSize.height.value))),
        )
    },
    build = { _, _ -> VerticalDragHandle() },
)

/** A row of items around a large one, before it is scrolled, in rooms of two widths. */
private fun carousel(width: Int) = Spec(
    kind = "carousel",
    variant = "centered-hero",
    form = "$width",
    source = "HorizontalCenteredHeroCarousel",
    states = listOf(emptyList()),
    width = width,
    height = CARD,
    content = { List(CARDS) { cover() } },
    build = { _, _ ->
        HorizontalCenteredHeroCarousel(rememberCarouselState { CARDS }, Modifier.width(width.dp).height(CARD.dp), itemSpacing = 8.dp) { index ->
            Box(Modifier.part("item$index").fillMaxSize().maskClip(MaterialTheme.shapes.extraLarge).background(LocalContentColor.current))
        }
    },
)

/** A carousel at rest at an item. `lengths`: those that crates/dui-native-map/src/content/widgets/keylines.rs gives the
 *  items on show, which the picture proves or not. Without a shape of the app the items are cut straight. */
private class Row(val source: String, val form: String, val at: Int, val lengths: List<Double>, val make: @Composable (CarouselState, Modifier, @Composable CarouselItemScope.(Int) -> Unit) -> Unit)

private const val ROW = 412
private const val ROW_CARDS = 8

private fun resting(row: Row) = Spec(
    kind = "carousel",
    form = "${row.form}-${row.at}",
    source = row.source,
    states = listOf(emptyList()),
    numbers = mapOf("resting" to 1),
    width = ROW,
    height = CARD,
    content = { row.lengths.map { room(it, cover()) } },
    build = { _, _ ->
        row.make(rememberCarouselState(row.at) { ROW_CARDS }, Modifier.width(ROW.dp).height(CARD.dp)) { index ->
            Box(Modifier.part("item$index").fillMaxSize().background(LocalContentColor.current))
        }
    },
)

private fun browsed(wish: Int, at: Int, vararg lengths: Double) = Row("HorizontalMultiBrowseCarousel", "browsed-$wish", at, lengths.toList()) { state, modifier, item ->
    HorizontalMultiBrowseCarousel(state, wish.dp, modifier, itemSpacing = 8.dp, content = item)
}

private fun cut(at: Int, vararg lengths: Double) = Row("HorizontalUncontainedCarousel", "uncontained", at, lengths.toList()) { state, modifier, item ->
    HorizontalUncontainedCarousel(state, 150.dp, modifier, itemSpacing = 8.dp, content = item)
}

private val rows = listOf(
    browsed(120, 0, 120.0, 120.0, 92.0, 56.0),
    browsed(120, 6, 56.0, 120.0, 120.0, 92.0),
    browsed(120, 7, 56.0, 92.0, 120.0, 120.0),
    browsed(140, 0, 135.48, 135.48, 77.04, 40.0),
    browsed(200, 6, 56.0, 200.0, 140.0),
    cut(0, 158.0, 158.0, 134.3),
    // The converter lays the row at its end: 80 of the 134.3 dp of the first item are inside.
    cut(7, 80.0, 158.0, 158.0),
).map(::resting)

private fun labelled(form: String, outlined: Boolean, minimized: Boolean, text: String, position: TextFieldLabelPosition) = Spec(
    kind = "text-field",
    frames = CARET_FRAMES,
    variant = "outlined".takeIf { outlined },
    form = form,
    source = if (outlined) "OutlinedTextField" else "TextField",
    states = listOf(emptyList(), listOf("focused")),
    width = WIDE,
    numbers = if (minimized) mapOf("label-minimized" to 1) else emptyMap(),
    content = { listOfNotNull(words("Label").at("label"), words(text).at("text").takeIf { text.isNotEmpty() }) },
    described = true,
    build = { _, interactions ->
        val state = rememberTextFieldState(text)
        if (outlined) OutlinedTextField(state, wide, labelPosition = position, label = { Label("Label") }, interactionSource = interactions)
        else TextField(state, wide, labelPosition = position, label = { Label("Label") }, interactionSource = interactions)
    },
)

private val labels = listOf(false, true).flatMap { outlined ->
    val at = { small: Boolean -> if (outlined) TextFieldLabelPosition.Cutout(small) else TextFieldLabelPosition.Inside(small) }
    listOf(labelled("label", outlined, false, "", at(false)), labelled("label-text", outlined, false, "Text", at(false)), labelled("label-minimized", outlined, true, "", at(true)))
}

val pageSpecs: List<Spec> = labels + listOf(handle, carousel(360), carousel(600)) + rows
