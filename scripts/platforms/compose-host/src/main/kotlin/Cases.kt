// The cases the Compose host draws: one Material 3 composable of a kind and variant in a set
// of the model's states. A case's id is `<kind>[.<variant>]-material3[-<state>...]`, as the
// Flutter host names its Material 3 cases, so the two hosts' cases line up.
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.width
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.LinearProgressIndicator
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.RadioButton
import androidx.compose.material3.SegmentedButton
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SingleChoiceSegmentedButtonRow
import androidx.compose.material3.Slider
import androidx.compose.material3.Switch
import androidx.compose.material3.TextButton
import androidx.compose.material3.TextField
import androidx.compose.material3.TriStateCheckbox
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.unit.dp

class Spec(
    val kind: String,
    val variant: String? = null,
    /** The composable and the arguments that give the variant. */
    val source: String,
    /** The model's states that hold in each case of this spec, one list per case. */
    val states: List<List<String>>,
    val texts: Map<String, Any> = emptyMap(),
    val numbers: Map<String, Number> = emptyMap(),
    /** What Compose answers about the composable's style in the states, if it says. */
    val style: (@Composable (Set<String>) -> Map<String, Any>)? = null,
    /** The composable in the states, driven by the interaction source the host fills. */
    val build: @Composable (Set<String>, MutableInteractionSource) -> Unit,
)

fun noop() {}

/** A width for composables that take all the width they are given, as a container gives it. */
val wide = Modifier.width(160.dp)

val buttonStates = listOf(emptyList(), listOf("disabled"), listOf("pressed"), listOf("hovered"), listOf("focused"))

private fun button(
    variant: String?,
    source: String,
    style: @Composable (Set<String>) -> Map<String, Any>,
    make: @Composable (enabled: Boolean, source: MutableInteractionSource, content: @Composable () -> Unit) -> Unit,
) = Spec(
    kind = "button",
    variant = variant,
    source = source,
    states = buttonStates,
    texts = mapOf("content" to "Button"),
    style = style,
    build = { states, interactions -> make("disabled" !in states, interactions) { Label("Button") } },
)

val specs: List<Spec> = listOf(
    button(null, "Button", { buttonStyle(it, ButtonDefaults.buttonColors(), ButtonDefaults.ContentPadding, null) }) { enabled, source, content ->
        Button(onClick = ::noop, enabled = enabled, interactionSource = source) { content() }
    },
    button("tonal", "FilledTonalButton", { buttonStyle(it, ButtonDefaults.filledTonalButtonColors(), ButtonDefaults.ContentPadding, null) }) { enabled, source, content ->
        FilledTonalButton(onClick = ::noop, enabled = enabled, interactionSource = source) { content() }
    },
    button("elevated", "ElevatedButton", { buttonStyle(it, ButtonDefaults.elevatedButtonColors(), ButtonDefaults.ContentPadding, null) }) { enabled, source, content ->
        ElevatedButton(onClick = ::noop, enabled = enabled, interactionSource = source) { content() }
    },
    button("outlined", "OutlinedButton", {
        buttonStyle(it, ButtonDefaults.outlinedButtonColors(), ButtonDefaults.ContentPadding, ButtonDefaults.outlinedButtonBorder("disabled" !in it))
    }) { enabled, source, content ->
        OutlinedButton(onClick = ::noop, enabled = enabled, interactionSource = source) { content() }
    },
    button("text", "TextButton", { buttonStyle(it, ButtonDefaults.textButtonColors(), ButtonDefaults.TextButtonContentPadding, null) }) { enabled, source, content ->
        TextButton(onClick = ::noop, enabled = enabled, interactionSource = source) { content() }
    },
    Spec(
        kind = "checkbox",
        source = "Checkbox",
        states = listOf(emptyList(), listOf("checked"), listOf("mixed"), listOf("disabled"), listOf("checked", "disabled"), listOf("pressed"), listOf("focused")),
        build = { states, source ->
            val enabled = "disabled" !in states
            if ("mixed" in states) {
                TriStateCheckbox(state = ToggleableState.Indeterminate, onClick = ::noop, enabled = enabled, interactionSource = source)
            } else {
                Checkbox(checked = "checked" in states, onCheckedChange = {}, enabled = enabled, interactionSource = source)
            }
        },
    ),
    Spec(
        kind = "radio-button",
        source = "RadioButton",
        states = listOf(emptyList(), listOf("checked"), listOf("disabled"), listOf("checked", "disabled"), listOf("pressed"), listOf("focused")),
        build = { states, source ->
            RadioButton(selected = "checked" in states, onClick = ::noop, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "switch",
        source = "Switch",
        states = listOf(emptyList(), listOf("checked"), listOf("disabled"), listOf("checked", "disabled"), listOf("pressed"), listOf("focused")),
        build = { states, source ->
            Switch(checked = "checked" in states, onCheckedChange = {}, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "slider",
        source = "Slider",
        states = listOf(emptyList(), listOf("disabled"), listOf("focused")),
        numbers = mapOf("value" to 0.25, "minimum" to 0, "maximum" to 1),
        build = { states, source ->
            Slider(value = 0.25f, onValueChange = {}, modifier = wide, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "progress-bar",
        source = "LinearProgressIndicator",
        states = listOf(emptyList()),
        numbers = mapOf("value" to 0.4, "minimum" to 0, "maximum" to 1),
        build = { _, _ -> LinearProgressIndicator(progress = { 0.4f }, modifier = wide) },
    ),
    Spec(
        kind = "progress-ring",
        source = "CircularProgressIndicator",
        states = listOf(emptyList()),
        numbers = mapOf("value" to 0.4, "minimum" to 0, "maximum" to 1),
        build = { _, _ -> CircularProgressIndicator(progress = { 0.4f }) },
    ),
    textField(null, "TextField"),
    textField("outlined", "OutlinedTextField"),
    Spec(
        kind = "segmented-control",
        source = "SingleChoiceSegmentedButtonRow",
        states = listOf(emptyList(), listOf("disabled")),
        texts = mapOf("segments" to listOf("One", "Two", "Three")),
        numbers = mapOf("index" to 0),
        build = { states, _ ->
            val labels = listOf("One", "Two", "Three")
            SingleChoiceSegmentedButtonRow {
                labels.forEachIndexed { index, label ->
                    SegmentedButton(
                        selected = index == 0,
                        onClick = ::noop,
                        shape = SegmentedButtonDefaults.itemShape(index, labels.size),
                        enabled = "disabled" !in states,
                        label = { Label(label) },
                    )
                }
            }
        },
    ),
    Spec(
        kind = "chip",
        variant = "filter",
        source = "FilterChip",
        states = listOf(emptyList(), listOf("selected"), listOf("disabled"), listOf("selected", "disabled"), listOf("pressed"), listOf("focused")),
        texts = mapOf("title" to "Chip"),
        build = { states, source ->
            FilterChip(
                selected = "selected" in states,
                onClick = ::noop,
                label = { Label("Chip") },
                enabled = "disabled" !in states,
                interactionSource = source,
            )
        },
    ),
)

private fun textField(variant: String?, source: String) = Spec(
    kind = "text-field",
    variant = variant,
    source = source,
    states = listOf(emptyList(), listOf("disabled"), listOf("focused")),
    texts = mapOf("placeholder" to "Placeholder"),
    build = { states, interactions ->
        val enabled = "disabled" !in states
        val placeholder: @Composable () -> Unit = { Label("Placeholder") }
        if (variant == "outlined") {
            OutlinedTextField("", {}, wide, enabled = enabled, placeholder = placeholder, interactionSource = interactions)
        } else {
            TextField("", {}, wide, enabled = enabled, placeholder = placeholder, interactionSource = interactions)
        }
    },
)
