// The chips of Material 3 with what their app may put beside the label.
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.ChipColors
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.InputChip
import androidx.compose.material3.InputChipDefaults
import androidx.compose.material3.SelectableChipColors
import androidx.compose.material3.SuggestionChip
import androidx.compose.material3.SuggestionChipDefaults
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.runtime.Composable

private const val AVATAR = 24

/** The pieces beside the label: the name of the slot and the size of what the app puts there. */
private class Beside(val form: String?, val leading: Boolean = false, val trailing: Boolean = false, val avatar: Boolean = false) {
    fun pieces(size: Int) = listOfNotNull(
        block(size).at("icon").takeIf { leading }, block(AVATAR).at("avatar").takeIf { avatar }, words("Chip").at("label"), block(size).at("trailing-icon").takeIf { trailing },
    )

    fun leading(size: Int): (@Composable () -> Unit)? = if (leading) ({ Block(size, "icon") }) else null

    fun trailing(size: Int): (@Composable () -> Unit)? = if (trailing) ({ Block(size, "trailing-icon") }) else null
}

private val alone = Beside(null)
private val between = Beside("icons", leading = true, trailing = true)
private val rest = listOf(emptyList<String>())
private val asked = listOf(emptyList(), listOf("disabled"), listOf("pressed"), listOf("hovered"), listOf("focused"))
private val chosen = listOf(emptyList(), listOf("selected"), listOf("disabled"), listOf("selected", "disabled"))

private fun ChipColors.named() = colors(
    "container" to containerColor, "label" to labelColor, "leading" to leadingIconContentColor, "trailing" to trailingIconContentColor,
    "disabledContainer" to disabledContainerColor, "disabledLabel" to disabledLabelColor,
    "disabledLeading" to disabledLeadingIconContentColor, "disabledTrailing" to disabledTrailingIconContentColor,
)

private fun SelectableChipColors.named() = colors(
    "container" to containerColor, "label" to labelColor, "leading" to leadingIconColor, "trailing" to trailingIconColor,
    "disabledContainer" to disabledContainerColor, "disabledLabel" to disabledLabelColor,
    "disabledLeading" to disabledLeadingIconColor, "disabledTrailing" to disabledTrailingIconColor,
    "selectedContainer" to selectedContainerColor, "selectedLabel" to selectedLabelColor,
    "selectedLeading" to selectedLeadingIconColor, "selectedTrailing" to selectedTrailingIconColor,
    "disabledSelectedContainer" to disabledSelectedContainerColor,
)

private fun chip(variant: String, source: String, beside: Beside, size: Int, states: List<List<String>>, style: @Composable (Boolean, Boolean) -> Map<String, Any>, make: @Composable (Set<String>, MutableInteractionSource) -> Unit) = Spec(
    kind = "chip",
    variant = variant,
    form = beside.form,
    source = source,
    states = states,
    content = { beside.pieces(size) },
    style = { style("disabled" !in it, "selected" in it) },
    build = make,
)

private fun assist(beside: Beside, states: List<List<String>>, size: Int = 18) = chip("assist", "AssistChip", beside, size, states, { enabled, _ ->
    AssistChipDefaults.assistChipColors().named() + mapOf("border" to border(AssistChipDefaults.assistChipBorder(enabled)))
}) { now, interactions ->
    AssistChip(::noop, { Label("Chip") }, enabled = "disabled" !in now, leadingIcon = beside.leading(size), trailingIcon = beside.trailing(size), interactionSource = interactions)
}

private fun suggestion(beside: Beside, states: List<List<String>>, size: Int = 18) = chip("suggestion", "SuggestionChip", beside, size, states, { enabled, _ ->
    SuggestionChipDefaults.suggestionChipColors().named() + mapOf("border" to border(SuggestionChipDefaults.suggestionChipBorder(enabled)))
}) { now, interactions ->
    SuggestionChip(::noop, { Label("Chip") }, enabled = "disabled" !in now, icon = beside.leading(size), interactionSource = interactions)
}

private fun input(beside: Beside, states: List<List<String>>, size: Int = 18) = chip("input", "InputChip", beside, size, states, { enabled, selected ->
    InputChipDefaults.inputChipColors().named() + mapOf("border" to border(InputChipDefaults.inputChipBorder(enabled, selected)))
}) { now, interactions ->
    InputChip(
        selected = "selected" in now, onClick = ::noop, label = { Label("Chip") }, enabled = "disabled" !in now, leadingIcon = beside.leading(size),
        avatar = if (beside.avatar) ({ Block(AVATAR, "avatar") }) else null, trailingIcon = beside.trailing(size), interactionSource = interactions,
    )
}

/** A filter chip shows no check of its own: the app gives it one as an icon, or none. */
private fun filter(beside: Beside, states: List<List<String>>, size: Int = 18) = chip("filter", "FilterChip", beside, size, states, { enabled, selected ->
    FilterChipDefaults.filterChipColors().named() + mapOf("border" to border(FilterChipDefaults.filterChipBorder(enabled, selected)))
}) { now, interactions ->
    FilterChip(
        selected = "selected" in now, onClick = ::noop, label = { Label("Chip") }, enabled = "disabled" !in now,
        leadingIcon = beside.leading(size), trailingIcon = beside.trailing(size), interactionSource = interactions,
    )
}

val chipSpecs: List<Spec> = listOf(
    filter(alone, chosen + listOf(listOf("pressed"), listOf("focused"))),
    filter(between, chosen),
    assist(alone, asked),
    assist(between, listOf(emptyList(), listOf("disabled"))),
    assist(Beside("large-icon", leading = true), rest, 24),
    suggestion(alone, asked),
    suggestion(Beside("icon", leading = true), listOf(emptyList(), listOf("disabled"))),
    input(alone, chosen),
    input(between, chosen),
    input(Beside("avatar", avatar = true), listOf(emptyList(), listOf("selected"))),
)
