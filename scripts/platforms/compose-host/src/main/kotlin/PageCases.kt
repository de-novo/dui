// The cases of what divides a page: the handle between two panes, the app bar with two rows,
// the row of items around a large one, and the places a field's label can take.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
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
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TwoRowsTopAppBar
import androidx.compose.material3.VerticalDragHandle
import androidx.compose.material3.VerticalDragHandleDefaults
import androidx.compose.material3.carousel.HorizontalCenteredHeroCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.dp

private const val PAGE = 360
private const val ICON = 24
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

private fun bar(subtitle: Boolean) = Spec(
    kind = "navigation-bar",
    variant = "two-rows",
    form = "subtitle".takeIf { subtitle },
    source = "TwoRowsTopAppBar",
    states = listOf(emptyList()),
    width = PAGE,
    content = { listOfNotNull(block(ICON).at("leading"), words("Title").at("title"), words("Subtitle").at("subtitle").takeIf { subtitle }, block(ICON).at("actions")) },
    style = { TopAppBarDefaults.topAppBarColors().run { colors("container" to containerColor, "navigation" to navigationIconContentColor, "title" to titleContentColor, "subtitle" to subtitleContentColor, "actions" to actionIconContentColor) } },
    build = { _, _ ->
        Box(Modifier.width(PAGE.dp)) {
            // Only the row on show is recorded: the other one is there too, transparent.
            TwoRowsTopAppBar(
                title = { expanded -> if (expanded) Label("Title") else androidx.compose.material3.Text("Title") },
                subtitle = if (subtitle) ({ expanded -> if (expanded) Label("Subtitle") else androidx.compose.material3.Text("Subtitle") }) else null,
                navigationIcon = { Block(ICON, "leading") },
                actions = { Block(ICON, "actions") },
                windowInsets = WindowInsets(0, 0, 0, 0),
            )
        }
    },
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

val pageSpecs: List<Spec> = labels + listOf(handle, bar(false), bar(true), carousel(360), carousel(600))
