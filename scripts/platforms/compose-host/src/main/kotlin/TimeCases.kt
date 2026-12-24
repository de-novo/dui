// The cases of the ways to choose a time: the dial, the two fields to type into, the two
// columns to scroll, and the dialog that holds one of them.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.IconButton
import androidx.compose.material3.ScrollFieldDefaults
import androidx.compose.material3.TextButton
import androidx.compose.material3.TimeInput
import androidx.compose.material3.TimeInputDefaults
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerColors
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.TimePickerDialog
import androidx.compose.material3.TimePickerDialogDefaults
import androidx.compose.material3.TimePickerDisplayMode
import androidx.compose.material3.TimePickerLayoutType
import androidx.compose.material3.TimePickerSelectionMode
import androidx.compose.material3.TimePickerState
import androidx.compose.material3.TimeScroll
import androidx.compose.material3.VibrantTimePickerDialog
import androidx.compose.material3.rememberTimePickerState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier

/** A time with the variant the model gives it. `beside` are the hours and the minutes before and after it. */
private class Time(
    val variant: String?, val hour: Int, val minute: Int, val shown: Int,
    val beside: List<Int> = listOf(shown - 1, shown + 1, minute - 1, minute + 1), val form: String? = null,
)

private val times = listOf(Time(null, 9, 30, 9), Time("pm", 21, 30, 9), Time("twenty-four", 19, 5, 19))
private val timeScreen = Screen(width = 420, height = 640)
/** High enough for the largest dial: Compose draws a smaller one where the height is under 384dp. */
private val wideTimeScreen = Screen(width = 640, height = 480)

private fun pad(number: Int) = number.toString().padStart(2, '0')

private fun pickerColors(picker: TimePickerColors): Map<String, Any> = picker.run {
    colors(
        "dial" to clockDialColor, "selector" to selectorColor, "container" to containerColor, "periodBorder" to periodSelectorBorderColor,
        "dialSelectedContent" to clockDialSelectedContentColor, "dialContent" to clockDialContentColor,
        "periodSelectedContainer" to periodSelectorSelectedContainerColor, "periodContainer" to periodSelectorContainerColor,
        "periodSelectedContent" to periodSelectorSelectedContentColor, "periodContent" to periodSelectorContentColor,
        "timeSelectedContainer" to timeSelectorSelectedContainerColor, "timeContainer" to timeSelectorContainerColor,
        "timeSelectedContent" to timeSelectorSelectedContentColor, "timeContent" to timeSelectorContentColor,
    )
}

@Composable
private fun inputColors(): Map<String, Any> = TimeInputDefaults.colors().run {
    colors(
        "container" to containerColor, "periodBorder" to periodSelectorBorderColor,
        "periodSelectedContainer" to periodSelectorSelectedContainerColor, "periodContainer" to periodSelectorContainerColor,
        "periodSelectedContent" to periodSelectorSelectedContentColor, "periodContent" to periodSelectorContentColor,
        "timeSelectedContainer" to timeTextFieldColors.focusedContainerColor, "timeContainer" to timeTextFieldColors.unfocusedContainerColor,
        "timeSelectedContent" to timeTextFieldColors.focusedTextColor, "timeContent" to timeTextFieldColors.unfocusedTextColor,
        "timeSelectedBorder" to timeTextFieldColors.focusedIndicatorColor, "cursor" to timeTextFieldColors.cursorColor,
    )
}

@Composable
private fun scrollColors(): Map<String, Any> = ScrollFieldDefaults.colors().run {
    colors("container" to containerColor, "content" to contentColor, "selectedContent" to selectedContentColor)
} + mapOf("height" to number(ScrollFieldDefaults.ScrollFieldHeight.value))

/** The values above and below the chosen ones. */
private fun beside(at: Time): List<Piece> =
    listOf("hour-before", "hour-after", "minute-before", "minute-after").zip(at.beside) { slot, value -> words(pad(value)).at(slot) }

/** @param minute whether the minutes are being chosen, not the hours
 *  @param given what else the app says, as numbers of the control */
private fun time(kind: String, source: String, at: Time, minute: Boolean, style: @Composable () -> Map<String, Any>, given: Map<String, Number> = emptyMap(), make: @Composable (TimePickerState) -> Unit) = Spec(
    kind = kind,
    frames = if (kind == "time-input") CARET_FRAMES else FRAMES,
    variant = at.variant,
    form = at.form ?: "minute${at.minute}".takeIf { minute },
    source = source,
    states = listOf(emptyList()),
    screen = if ("horizontal" in given) wideTimeScreen else timeScreen,
    numbers = mapOf<String, Number>("hour" to at.shown, "minute" to at.minute) + (if (minute) mapOf("minute-dial" to 1) else emptyMap()) + given,
    content = { listOf(words(pad(at.shown)).at("hour"), words(pad(at.minute)).at("minute")) + if (kind == "time-scroll") beside(at) else emptyList() },
    described = true,
    style = { style() },
    build = { _, _ ->
        val state = rememberTimePickerState(at.hour, at.minute, is24Hour = at.variant == "twenty-four")
        LaunchedEffect(Unit) { if (minute) state.selection = TimePickerSelectionMode.Minute }
        make(state)
    },
)

private fun dial(at: Time, minute: Boolean = false) = time("time-picker", "TimePicker", at, minute, { pickerColors(TimePickerDefaults.colors()) }) { TimePicker(it) }

/** The dial beside the time, as on a screen that is wider than high. */
private fun wide(at: Time) = Time(at.variant, at.hour, at.minute, at.shown, form = "horizontal").let { shown ->
    time("time-picker", "TimePicker(layoutType = Horizontal)", shown, false, { pickerColors(TimePickerDefaults.colors()) }, mapOf("horizontal" to 1)) { TimePicker(it, layoutType = TimePickerLayoutType.Horizontal) }
}
private fun input(at: Time, minute: Boolean = false) = time("time-input", "TimeInput", at, minute, { inputColors() }) { TimeInput(it) }
private fun scroll(at: Time) = time("time-scroll", "TimeScroll", at, false, { pickerColors(TimePickerDefaults.colors()) + mapOf("field" to scrollColors()) }) {
    TimeScroll(it, TimePickerDefaults.shapes())
}

private val modes = listOf("picker" to TimePickerDisplayMode.Picker, "input" to TimePickerDisplayMode.Input, "scroll" to TimePickerDisplayMode.Scroll)

private const val INSIDE = 200
private const val ICON = 24

/** The dialog with its title, a button that toggles its mode, and both buttons, around a block. */
private fun dialog(vibrant: Boolean, form: String, mode: TimePickerDisplayMode) = Spec(
    kind = "dialog",
    variant = if (vibrant) "time-picker-vibrant" else "time-picker",
    form = form,
    source = if (vibrant) "VibrantTimePickerDialog" else "TimePickerDialog",
    states = listOf(emptyList()),
    content = {
        listOf(
            block(INSIDE), inner("icon-button", content = listOf(block(ICON))).at("toggle"),
            inner("button", "text", content = listOf(words("Cancel"))).at("dismiss"), inner("button", "text", content = listOf(words("OK"))).at("confirm"),
        ) + listOfNotNull(words(if (mode == TimePickerDisplayMode.Input) "Enter Time" else "Select Time").at("title").takeIf { !vibrant })
    },
    screen = Screen(width = 420, height = 420),
    opened = "dialog",
    described = true,
    style = {
        val defaults = TimePickerDialogDefaults
        colors("container" to if (vibrant) defaults.vibrantContainerColor else defaults.containerColor)
    },
    build = { _, _ ->
        val confirm = @Composable { TextButton(::noop) { Label("OK") } }
        val dismiss = @Composable { TextButton(::noop) { Label("Cancel") } }
        val toggle = @Composable { IconButton(::noop) { Block(ICON, "toggle") } }
        val title = @Composable { TimePickerDialogDefaults.Title(mode) }
        FullScreen {
            if (vibrant) VibrantTimePickerDialog(::noop, confirm, Modifier.part("dialog"), modeToggleButton = toggle, dismissButton = dismiss) { Block(INSIDE) }
            else TimePickerDialog(::noop, confirm, title, Modifier.part("dialog"), modeToggleButton = toggle, dismissButton = dismiss) { Block(INSIDE) }
        }
    },
)

val timeSpecs: List<Spec> = times.flatMap { listOf(dial(it), input(it), scroll(it)) } + times.map(::wide) +
    listOf(dial(times[0], minute = true), dial(Time(null, 9, 32, 9), minute = true), input(times[0], minute = true)) +
    // The columns have no ends: the last value stands above the first one.
    listOf(scroll(Time(null, 0, 0, 12, listOf(11, 1, 59, 1), "midnight")), scroll(Time("twenty-four", 23, 59, 23, listOf(22, 0, 58, 0), "last"))) +
    modes.map { (name, mode) -> dialog(false, name, mode) } + dialog(true, "input", TimePickerDisplayMode.Input)
