// The cases of the ways to choose a date: a calendar with one day or a range of them, and the
// fields to type them into. The dates are in January 2025, far from the day the host runs on.
@file:OptIn(ExperimentalMaterial3Api::class)

import androidx.compose.foundation.layout.height
import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.DatePickerDialog
import androidx.compose.material3.DateRangePicker
import androidx.compose.material3.DisplayMode
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.SelectableDates
import androidx.compose.material3.TextButton
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberDateRangePickerState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

private const val DAY = 86_400_000L
/** The 10th and the 16th of January 2025, in milliseconds since 1970. */
private const val START = 1_736_467_200_000L
private const val END = START + 6 * DAY
private const val RANGE_HEIGHT = 560
private const val INSIDE = 200

@Composable
private fun dateStyle(): Map<String, Any> = DatePickerDefaults.colors().run {
    colors(
        "container" to containerColor, "title" to titleContentColor, "headline" to headlineContentColor, "weekday" to weekdayContentColor,
        "subhead" to subheadContentColor, "navigation" to navigationContentColor, "day" to dayContentColor,
        "selectedDayContainer" to selectedDayContainerColor, "selectedDay" to selectedDayContentColor,
        "rangeContainer" to dayInSelectionRangeContainerColor, "range" to dayInSelectionRangeContentColor, "divider" to dividerColor,
        "disabledDay" to disabledDayContentColor, "disabledSelectedDayContainer" to disabledSelectedDayContainerColor, "disabledSelectedDay" to disabledSelectedDayContentColor,
        "today" to todayContentColor, "todayBorder" to todayDateBorderColor,
    )
}

/** What the calendar writes for the dates, and what the fields do. */
private fun written(range: Boolean, input: Boolean, empty: Boolean): List<Piece> =
    chosen(range, input).takeIf { !empty }.orEmpty() + listOfNotNull(
        words("January 2025").at("month").takeIf { !input },
        words("February 2025").at("next-month").takeIf { range && !input },
    )

private fun chosen(range: Boolean, input: Boolean): List<Piece> = listOfNotNull(
    words("Jan 10, 2025").at("headline"),
    words("Jan 16, 2025").at("headline-end").takeIf { range },
    words("01/10/2025").at("text").takeIf { input },
    words("01/16/2025").at("text-end").takeIf { input && range },
)

/** January 2025 starts on a Wednesday, and February, which a range shows under it, on a
 *  Saturday. The places of their days count from 0. */
private fun days(range: Boolean, empty: Boolean): Map<String, Number> =
    mapOf<String, Number>("days" to 31, "firstWeekday" to 3) + (if (empty) emptyMap() else mapOf("index" to 9)) + (if (range && !empty) mapOf("range-end" to 15) else emptyMap()) + if (range) mapOf("next-days" to 28, "next-firstWeekday" to 6) else emptyMap()

/** The days that an app allows: none in the first week, nor the one that is chosen, nor one in the range after it. */
private val CLOSED = listOf(0, 1, 2, 3, 9, 12)
private object Limited : SelectableDates {
    override fun isSelectableDate(utcTimeMillis: Long): Boolean = (utcTimeMillis - START) / DAY + 9 !in CLOSED.map { it.toLong() }
}

/** The numbers of the days that the app does not allow, as the calendar counts them. */
private val closedDays: Map<String, Number> = CLOSED.withIndex().associate { (at, day) -> (if (at == 0) "closed" else "closed-${at + 1}") to day }

/** @param empty whether no date is chosen yet; the month on show is the same
 *  @param limited whether the app allows only some of the days */
private fun date(range: Boolean, input: Boolean, empty: Boolean, limited: Boolean = false) = Spec(
    kind = "date-picker",
    variant = listOfNotNull("range".takeIf { range }, "input".takeIf { input }).joinToString("-").ifEmpty { null },
    form = if (limited) "limited" else "empty".takeIf { empty },
    source = if (range) "DateRangePicker" else "DatePicker",
    states = listOf(emptyList()),
    // Wide enough for both dates of a range in one line.
    screen = Screen(width = if (range) 496 else 400, height = 640),
    // The months of a range scroll in the height they are given.
    height = RANGE_HEIGHT.takeIf { range && !input },
    frames = if (input) CARET_FRAMES else FRAMES,
    described = true,
    numbers = days(range, empty) + if (limited) closedDays else emptyMap(),
    content = { written(range, input, empty) },
    style = { dateStyle() },
    build = { _, _ ->
        val mode = if (input) DisplayMode.Input else DisplayMode.Picker
        val allowed = if (limited) Limited else DatePickerDefaults.AllDates
        if (range) DateRangePicker(rememberDateRangePickerState(START.takeIf { !empty }, END.takeIf { !empty }, START, initialDisplayMode = mode, selectableDates = allowed), if (input) Modifier else Modifier.height(RANGE_HEIGHT.dp))
        else DatePicker(rememberDatePickerState(START.takeIf { !empty }, START, initialDisplayMode = mode, selectableDates = allowed))
    },
)

/** The dialog around a picker, here around a block. */
private val dialog = Spec(
    kind = "dialog",
    variant = "date-picker",
    source = "DatePickerDialog",
    states = listOf(emptyList()),
    screen = Screen(width = 420, height = 700),
    opened = "dialog",
    described = true,
    content = { listOf(block(INSIDE), inner("button", "text", content = listOf(words("Cancel"))).at("dismiss"), inner("button", "text", content = listOf(words("OK"))).at("confirm")) },
    style = { DatePickerDefaults.colors().run { colors("container" to containerColor) } + mapOf("elevation" to number(DatePickerDefaults.TonalElevation.value)) },
    build = { _, _ ->
        FullScreen {
            DatePickerDialog(::noop, { TextButton(::noop) { Label("OK") } }, Modifier.part("dialog"), dismissButton = { TextButton(::noop) { Label("Cancel") } }) { Block(INSIDE) }
        }
    },
)

private val both = listOf(false, true)

val dateSpecs: List<Spec> = listOf(dialog) + both.map { range -> date(range, input = false, empty = false, limited = true) } + both.flatMap { empty -> both.flatMap { range -> both.map { input -> date(range, input, empty) } } }
