// The cases of the buttons that belong together: toggle buttons, the two halves of a split
// button, a split button, and a group of buttons.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.BorderStroke
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.PaddingValues
import androidx.compose.material3.ButtonColors
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.ButtonGroup
import androidx.compose.material3.ButtonGroupDefaults
import androidx.compose.material3.ElevatedToggleButton
import androidx.compose.material3.ElevatedToggleButtonDefaults
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilledTonalToggleButton
import androidx.compose.material3.FilledTonalToggleButtonDefaults
import androidx.compose.material3.OutlinedToggleButton
import androidx.compose.material3.OutlinedToggleButtonDefaults
import androidx.compose.material3.SplitButtonDefaults
import androidx.compose.material3.SplitButtonLayout
import androidx.compose.material3.SplitButtonShapes
import androidx.compose.material3.ToggleButton
import androidx.compose.material3.ToggleButtonColors
import androidx.compose.material3.ToggleButtonDefaults
import androidx.compose.material3.ToggleButtonShapes
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.unit.Dp

private val toggleStates = buttonStates + listOf(listOf("selected"), listOf("selected", "disabled"), listOf("selected", "pressed"))

private typealias Toggle = @Composable (checked: Boolean, enabled: Boolean, source: MutableInteractionSource, content: @Composable () -> Unit) -> Unit

private fun toggle(variant: String, source: String, style: @Composable (Set<String>) -> Map<String, Any>, make: Toggle) = Spec(
    kind = "button",
    variant = variant,
    source = source,
    states = toggleStates,
    texts = mapOf("content" to "Button"),
    style = style,
    build = { states, interactions -> make("selected" in states, "disabled" !in states, interactions) { Label("Button") } },
)

/** What a toggle button's defaults answer: each color, and its corner in each state. */
@Composable
private fun toggleStyle(colors: ToggleButtonColors, shapes: ToggleButtonShapes, border: BorderStroke? = null): Map<String, Any> {
    val size = Size(ButtonDefaults.MinWidth.value, ToggleButtonDefaults.MinHeight.value)
    return colors.run {
        colors(
            "container" to containerColor, "content" to contentColor,
            "disabledContainer" to disabledContainerColor, "disabledContent" to disabledContentColor,
            "checkedContainer" to checkedContainerColor, "checkedContent" to checkedContentColor,
        )
    } + buildMap {
        put("corners", mapOf("shape" to corner(shapes.shape, size), "pressed" to corner(shapes.pressedShape, size), "checked" to corner(shapes.checkedShape, size)))
        border?.let { put("border", border(it)) }
    }
}

private val toggles = listOf(
    toggle("toggle", "ToggleButton", { toggleStyle(ToggleButtonDefaults.colors(), ToggleButtonDefaults.shapesFor(ToggleButtonDefaults.MinHeight)) }) { checked, enabled, source, content ->
        ToggleButton(checked, {}, enabled = enabled, interactionSource = source) { content() }
    },
    toggle("toggle-tonal", "FilledTonalToggleButton", {
        toggleStyle(FilledTonalToggleButtonDefaults.colors(), FilledTonalToggleButtonDefaults.shapesFor(ToggleButtonDefaults.MinHeight))
    }) { checked, enabled, source, content ->
        FilledTonalToggleButton(checked, {}, enabled = enabled, interactionSource = source) { content() }
    },
    toggle("toggle-elevated", "ElevatedToggleButton", {
        toggleStyle(ElevatedToggleButtonDefaults.colors(), ElevatedToggleButtonDefaults.shapesFor(ToggleButtonDefaults.MinHeight))
    }) { checked, enabled, source, content ->
        ElevatedToggleButton(checked, {}, enabled = enabled, interactionSource = source) { content() }
    },
    toggle("toggle-outlined", "OutlinedToggleButton", {
        toggleStyle(
            OutlinedToggleButtonDefaults.colors(),
            OutlinedToggleButtonDefaults.shapesFor(ToggleButtonDefaults.MinHeight),
            OutlinedToggleButtonDefaults.border("disabled" !in it, "selected" in it),
        )
    }) { checked, enabled, source, content ->
        OutlinedToggleButton(checked, {}, enabled = enabled, interactionSource = source) { content() }
    },
)

/** One kind of split button: its colors, its border, and the composables of its two halves. */
private class Split(
    val variant: String,
    val leading: String,
    val trailing: String,
    val colors: @Composable () -> ButtonColors,
    val border: @Composable (enabled: Boolean) -> BorderStroke? = { null },
    val lead: @Composable (enabled: Boolean, source: MutableInteractionSource, content: @Composable () -> Unit) -> Unit,
    val trail: Toggle,
)

private val splits = listOf(
    Split(
        "filled", "SplitButtonDefaults.LeadingButton", "SplitButtonDefaults.TrailingButton", { ButtonDefaults.buttonColors() },
        lead = { enabled, source, content -> SplitButtonDefaults.LeadingButton(::noop, enabled = enabled, interactionSource = source) { content() } },
        trail = { checked, enabled, source, content -> SplitButtonDefaults.TrailingButton(checked, {}, enabled = enabled, interactionSource = source) { content() } },
    ),
    Split(
        "tonal", "SplitButtonDefaults.TonalLeadingButton", "SplitButtonDefaults.TonalTrailingButton", { ButtonDefaults.filledTonalButtonColors() },
        lead = { enabled, source, content -> SplitButtonDefaults.TonalLeadingButton(::noop, enabled = enabled, interactionSource = source) { content() } },
        trail = { checked, enabled, source, content -> SplitButtonDefaults.TonalTrailingButton(checked, {}, enabled = enabled, interactionSource = source) { content() } },
    ),
    Split(
        "elevated", "SplitButtonDefaults.ElevatedLeadingButton", "SplitButtonDefaults.ElevatedTrailingButton", { ButtonDefaults.elevatedButtonColors() },
        lead = { enabled, source, content -> SplitButtonDefaults.ElevatedLeadingButton(::noop, enabled = enabled, interactionSource = source) { content() } },
        trail = { checked, enabled, source, content -> SplitButtonDefaults.ElevatedTrailingButton(checked, {}, enabled = enabled, interactionSource = source) { content() } },
    ),
    Split(
        "outlined", "SplitButtonDefaults.OutlinedLeadingButton", "SplitButtonDefaults.OutlinedTrailingButton", { ButtonDefaults.outlinedButtonColors() },
        border = { ButtonDefaults.outlinedButtonBorder(it) },
        lead = { enabled, source, content -> SplitButtonDefaults.OutlinedLeadingButton(::noop, enabled = enabled, interactionSource = source) { content() } },
        trail = { checked, enabled, source, content -> SplitButtonDefaults.OutlinedTrailingButton(checked, {}, enabled = enabled, interactionSource = source) { content() } },
    ),
)

/** The icon size `SplitButtonDefaults` names for the trailing half. */
private val trailingIcon = SplitButtonDefaults.TrailingIconSize.value.toInt()

@Composable
private fun splitStyle(states: Set<String>, split: Split, shapes: SplitButtonShapes, padding: PaddingValues, minWidth: Dp?): Map<String, Any> {
    val height = SplitButtonDefaults.SmallContainerHeight.value
    // Wide enough that no corner is limited by the width.
    val size = Size(height * 2, height)
    return buttonStyle(states, split.colors(), padding, split.border("disabled" !in states)) + buildMap {
        put("corners", mapOf("shape" to corners(shapes.shape, size), "pressed" to shapes.pressedShape?.let { corners(it, size) }, "checked" to shapes.checkedShape?.let { corners(it, size) }).filterValues { it != null })
        minWidth?.let { put("trailingIconSize", number(it.value)) }
    }
}

private fun halves(split: Split) = listOf(
    Spec(
        kind = "split-button-leading",
        variant = split.variant,
        source = split.leading,
        states = buttonStates,
        texts = mapOf("content" to "Save"),
        style = { splitStyle(it, split, SplitButtonDefaults.leadingButtonShapesFor(SplitButtonDefaults.SmallContainerHeight), SplitButtonDefaults.SmallLeadingButtonContentPadding, null) },
        build = { states, interactions -> split.lead("disabled" !in states, interactions) { Label("Save") } },
    ),
    Spec(
        kind = "split-button-trailing",
        variant = split.variant,
        source = split.trailing,
        states = toggleStates,
        content = { listOf(block(trailingIcon)) },
        style = { splitStyle(it, split, SplitButtonDefaults.trailingButtonShapesFor(SplitButtonDefaults.SmallContainerHeight), SplitButtonDefaults.SmallTrailingButtonContentPadding, SplitButtonDefaults.TrailingIconSize) },
        build = { states, interactions -> split.trail("selected" in states, "disabled" !in states, interactions) { Block(trailingIcon) } },
    ),
)

private val splitButton = Spec(
    kind = "split-button",
    source = "SplitButtonLayout",
    states = listOf(emptyList()),
    content = { listOf(
        inner("split-button-leading", "filled", content = listOf(words("Save"))).at("leading"),
        inner("split-button-trailing", "filled", content = listOf(block(trailingIcon))).at("trailing"),
    ) },
    style = { mapOf("spacing" to number(SplitButtonDefaults.Spacing.value)) },
    build = { _, _ ->
        SplitButtonLayout(
            leadingButton = { SplitButtonDefaults.LeadingButton(::noop, Modifier.part("leading")) { Label("Save") } },
            trailingButton = { SplitButtonDefaults.TrailingButton(false, {}, Modifier.part("trailing")) { Block(trailingIcon) } },
        )
    },
)

private val buttonGroup = Spec(
    kind = "button-group",
    source = "ButtonGroup",
    states = listOf(emptyList()),
    content = { listOf(
        inner("button", content = listOf(words("Day"))),
        inner("button", "toggle-grouped", content = listOf(words("Week"))),
        inner("button", "toggle-grouped", listOf("selected"), listOf(words("Month"))),
    ) },
    described = true,
    style = { mapOf("spacing" to number(ButtonGroupDefaults.HorizontalArrangement.spacing.value)) },
    build = { _, _ ->
        ButtonGroup(overflowIndicator = { ButtonGroupDefaults.OverflowIndicator(it) }) {
            clickableItem(onClick = ::noop, label = "Day")
            toggleableItem(checked = false, label = "Week", onCheckedChange = {})
            toggleableItem(checked = true, label = "Month", onCheckedChange = {})
        }
    },
)

val groupedButtonSpecs: List<Spec> = toggles + splits.flatMap(::halves) + splitButton + buttonGroup
