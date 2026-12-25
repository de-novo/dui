// Calendars and clocks whose parts the app gives a color of its own.
@file:OptIn(ExperimentalMaterial3Api::class)

import androidx.compose.material3.DatePicker
import androidx.compose.material3.DatePickerDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.TimePicker
import androidx.compose.material3.TimePickerDefaults
import androidx.compose.material3.rememberDatePickerState
import androidx.compose.material3.rememberTimePickerState

/** The 10th of January 2025, in milliseconds since 1970. */
private const val CHOSEN = 1_736_467_200_000L
private const val HOUR = 10
private const val MINUTE = 30

private val calendar = mapOf(
    "titleContentColor" to green, "headlineContentColor" to red, "weekdayContentColor" to blue,
    "navigationContentColor" to green, "dayContentColor" to blue, "selectedDayContentColor" to sand,
    "selectedDayContainerColor" to red, "dividerColor" to red,
)

private val clock = mapOf(
    "clockDialColor" to sand, "selectorColor" to red, "clockDialSelectedContentColor" to sand,
    "clockDialContentColor" to blue, "periodSelectorBorderColor" to red, "periodSelectorSelectedContainerColor" to green,
    "periodSelectorContainerColor" to sand, "periodSelectorSelectedContentColor" to sand, "periodSelectorContentColor" to red,
    "timeSelectorSelectedContainerColor" to red, "timeSelectorContainerColor" to sand, "timeSelectorSelectedContentColor" to sand,
    "timeSelectorContentColor" to green,
)

private val dateState = mapOf("type" to "rememberDatePickerState", "arguments" to mapOf("initialSelectedDateMillis" to CHOSEN, "initialDisplayedMonthMillis" to CHOSEN))
private val timeState = mapOf("type" to "rememberTimePickerState", "arguments" to mapOf("initialHour" to HOUR, "initialMinute" to MINUTE, "is24Hour" to false))

internal val pickerPartSpecs = listOf(
    part("calendar", "DatePicker", mapOf("state" to dateState), "DatePickerColors", calendar, screen = Screen(width = 400, height = 640)) {
        val colors = DatePickerDefaults.colors(
            titleContentColor = green, headlineContentColor = red, weekdayContentColor = blue,
            navigationContentColor = green, dayContentColor = blue, selectedDayContentColor = sand,
            selectedDayContainerColor = red, dividerColor = red,
        )
        DatePicker(rememberDatePickerState(CHOSEN, CHOSEN), colors = colors)
    },
    part("clock", "TimePicker", mapOf("state" to timeState), "TimePickerColors", clock, screen = Screen(width = 400, height = 640)) {
        val colors = TimePickerDefaults.colors(
            clockDialColor = sand, selectorColor = red, clockDialSelectedContentColor = sand,
            clockDialContentColor = blue, periodSelectorBorderColor = red, periodSelectorSelectedContainerColor = green,
            periodSelectorContainerColor = sand, periodSelectorSelectedContentColor = sand, periodSelectorContentColor = red,
            timeSelectorSelectedContainerColor = red, timeSelectorContainerColor = sand, timeSelectorSelectedContentColor = sand,
            timeSelectorContentColor = green,
        )
        TimePicker(rememberTimePickerState(HOUR, MINUTE, is24Hour = false), colors = colors)
    },
)
