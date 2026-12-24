// The cases the Compose host draws: one Material 3 composable of a kind and variant in a set
// of the model's states. A case's id is `<kind>[.<variant>]-compose[-<size>][-<form>][-<state>...]`, as the
// other hosts name theirs.
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CircularProgressIndicator
import androidx.compose.material3.ElevatedButton
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.Icon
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
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.PathParser
import androidx.compose.ui.state.ToggleableState
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.unit.dp

/** The size of the screen, and the window around the composable: none when it covers it. */
class Screen(val width: Int = 640, val height: Int = 320, val margin: Int = MARGIN)

class Spec(
    val kind: String,
    val variant: String? = null,
    val size: String? = null,
    /** What tells the case from another one of the same kind, variant and size, in its id. */
    val form: String? = null,
    /** The composable and the arguments that give the variant. */
    val source: String,
    /** The model's states that hold in each case of this spec, one list per case. */
    val states: List<List<String>>,
    val texts: Map<String, Any> = emptyMap(),
    val numbers: Map<String, Number> = emptyMap(),
    /** What the case puts into the composable in the states, beside the texts above. */
    val content: (Set<String>) -> List<Piece> = { emptyList() },
    /** The size the app gives the composable, as a container would, if it gives one. */
    val width: Int? = null,
    val height: Int? = null,
    /** The screen the app covers in points, for a composable whose place or size follows it. */
    val screen: Screen = Screen(),
    /** Frames of animation before the picture. */
    val frames: Int = FRAMES,
    /** The part the case is about, when the composable opens it over the screen, such as a dialog. */
    val opened: String? = null,
    /** Whether a pointer presses it: a composable may not listen to the interactions given to it. */
    val pointer: Boolean = false,
    /** Whether the facts list the texts and boxes the composable makes itself. */
    val described: Boolean = false,
    /** The composable with its arguments and style inputs, as the converter reads them. */
    val tree: Map<String, Any>? = null,
    /** What Compose answers about the composable's style in the states, if it says. */
    val style: (@Composable (Set<String>) -> Map<String, Any>)? = null,
    /** The composable in the states, driven by the interaction source the host fills. */
    val build: @Composable (Set<String>, MutableInteractionSource) -> Unit,
)

fun noop() {}

/** The Material Symbols "done" icon, a check on a 24 dp grid. */
val done: ImageVector = ImageVector.Builder("done", 24.dp, 24.dp, 24f, 24f).apply {
    addPath(PathParser().parsePathString("M9 16.17L4.83 12l-1.42 1.41L9 19 21 7l-1.41-1.41z").toNodes(), fill = SolidColor(Color.Black))
}.build()

/** A width for composables that take all the width they are given, as a container gives it. */
const val WIDE = 160
val wide = Modifier.width(WIDE.dp)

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
        style = { checkboxStyle() },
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
        style = { radioStyle() },
        states = listOf(emptyList(), listOf("checked"), listOf("disabled"), listOf("checked", "disabled"), listOf("pressed"), listOf("focused")),
        build = { states, source ->
            RadioButton(selected = "checked" in states, onClick = ::noop, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "switch",
        source = "Switch",
        style = { switchStyle() },
        states = listOf(emptyList(), listOf("checked"), listOf("disabled"), listOf("checked", "disabled"), listOf("pressed"), listOf("focused")),
        build = { states, source ->
            Switch(checked = "checked" in states, onCheckedChange = {}, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "slider",
        source = "Slider",
        style = { sliderStyle() },
        width = WIDE,
        states = listOf(emptyList(), listOf("disabled"), listOf("focused")),
        numbers = mapOf("value" to 0.25, "minimum" to 0, "maximum" to 1),
        build = { states, source ->
            Slider(value = 0.25f, onValueChange = {}, modifier = wide, enabled = "disabled" !in states, interactionSource = source)
        },
    ),
    Spec(
        kind = "progress-bar",
        source = "LinearProgressIndicator",
        style = { linearProgressStyle() },
        width = WIDE,
        states = listOf(emptyList()),
        numbers = mapOf("value" to 0.4, "minimum" to 0, "maximum" to 1),
        build = { _, _ -> LinearProgressIndicator(progress = { 0.4f }, modifier = wide) },
    ),
    Spec(
        kind = "progress-ring",
        source = "CircularProgressIndicator",
        style = { circularProgressStyle() },
        states = listOf(emptyList()),
        numbers = mapOf("value" to 0.4, "minimum" to 0, "maximum" to 1),
        build = { _, _ -> CircularProgressIndicator(progress = { 0.4f }) },
    ),
    textField(null, "TextField"),
    textField("outlined", "OutlinedTextField"),
    selectedField(),
    Spec(
        kind = "segmented-control",
        source = "SingleChoiceSegmentedButtonRow",
        style = { segmentedStyle() },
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
        style = { filterChipStyle(it) },
        states = listOf(emptyList(), listOf("selected"), listOf("disabled"), listOf("selected", "disabled"), listOf("pressed"), listOf("focused")),
        texts = mapOf("title" to "Chip"),
        build = { states, source ->
            FilterChip(
                selected = "selected" in states,
                onClick = ::noop,
                label = { Label("Chip") },
                // Compose leaves the check to the app; its documentation puts the Material "done"
                // icon there when the chip is selected, at the chip's icon size.
                leadingIcon = if ("selected" in states) {
                    { Icon(done, null, Modifier.size(FilterChipDefaults.IconSize)) }
                } else {
                    null
                },
                enabled = "disabled" !in states,
                interactionSource = source,
            )
        },
    ),
) + groupedButtonSpecs + floatingButtonSpecs + toolbarSpecs + searchSpecs +
    listSpecs + navigationSpecs + sliderSpecs + progressSpecs +
    timeSpecs + dateSpecs + iconButtonSpecs + menuSpecs + textMenuSpecs + overlaySpecs + pageSpecs + appBarSpecs + partSpecs

/// Three selected letters: a state keeps its selection until the field loses the focus.
private fun selectedField() = Spec(
    kind = "text-field",
    form = "selecting",
    source = "TextField(state: initialSelection)",
    // With the focus this host draws the handles of a desktop, which no Android device has.
    states = listOf(emptyList()),
    texts = mapOf("string" to "Selected"),
    numbers = mapOf("selecting" to 1, "selection-start" to 0, "selection-end" to 3),
    style = { textFieldStyle(false) },
    width = WIDE,
    build = { _, interactions -> TextField(rememberTextFieldState("Selected", TextRange(0, 3)), wide, interactionSource = interactions) },
)

private fun textField(variant: String?, source: String) = Spec(
    kind = "text-field",
    frames = CARET_FRAMES,
    variant = variant,
    source = source,
    states = listOf(emptyList(), listOf("disabled"), listOf("focused")),
    texts = mapOf("placeholder" to "Placeholder"),
    style = { textFieldStyle(variant == "outlined") },
    width = WIDE,
    build = { states, interactions ->
        val enabled = "disabled" !in states
        // Of the two forms of a field only this one draws its caret by the interactions alone.
        val text = rememberTextFieldState()
        val placeholder: @Composable () -> Unit = { Label("Placeholder") }
        if (variant == "outlined") {
            OutlinedTextField(text, wide, enabled = enabled, placeholder = placeholder, interactionSource = interactions)
        } else {
            TextField(text, wide, enabled = enabled, placeholder = placeholder, interactionSource = interactions)
        }
    },
)
