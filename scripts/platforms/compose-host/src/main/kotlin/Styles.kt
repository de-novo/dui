// What Material 3's `…Defaults` objects answer for the composables other than buttons, in the
// current theme: every color of a kind, and the sizes the defaults name. Each map is the
// `style` the measured file records for the kind's cases.
import androidx.compose.foundation.BorderStroke
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.ProgressIndicatorDefaults
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.SegmentedButtonDefaults
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.unit.Dp

fun colors(vararg pairs: Pair<String, Color>): Map<String, Any> = mapOf("colors" to pairs.associate { (name, color) -> name to hex(color) })

private fun dp(value: Dp) = number(value.value)

private fun cap(cap: StrokeCap) = when (cap) {
    StrokeCap.Round -> "round"
    StrokeCap.Square -> "square"
    else -> "butt"
}

fun border(stroke: BorderStroke): Map<String, Any> =
    buildMap {
        put("width", dp(stroke.width))
        (stroke.brush as? SolidColor)?.let { put("color", hex(it.value)) }
    }

@Composable
fun checkboxStyle(): Map<String, Any> = CheckboxDefaults.colors().run {
    colors(
        "checkedCheckmark" to checkedCheckmarkColor, "uncheckedCheckmark" to uncheckedCheckmarkColor,
        "checkedBox" to checkedBoxColor, "uncheckedBox" to uncheckedBoxColor,
        "disabledCheckedBox" to disabledCheckedBoxColor, "disabledUncheckedBox" to disabledUncheckedBoxColor,
        "disabledIndeterminateBox" to disabledIndeterminateBoxColor, "checkedBorder" to checkedBorderColor,
        "uncheckedBorder" to uncheckedBorderColor, "disabledBorder" to disabledBorderColor,
        "disabledUncheckedBorder" to disabledUncheckedBorderColor,
        "disabledIndeterminateBorder" to disabledIndeterminateBorderColor, "disabledCheckmark" to disabledCheckmarkColor,
    ) + mapOf("strokeWidth" to dp(CheckboxDefaults.StrokeWidth))
}

@Composable
fun radioStyle(): Map<String, Any> = RadioButtonDefaults.colors().run {
    colors(
        "selected" to selectedColor, "unselected" to unselectedColor,
        "disabledSelected" to disabledSelectedColor, "disabledUnselected" to disabledUnselectedColor,
    )
}

@Composable
fun switchStyle(): Map<String, Any> = SwitchDefaults.colors().run {
    colors(
        "checkedThumb" to checkedThumbColor, "checkedTrack" to checkedTrackColor, "checkedBorder" to checkedBorderColor,
        "uncheckedThumb" to uncheckedThumbColor, "uncheckedTrack" to uncheckedTrackColor,
        "uncheckedBorder" to uncheckedBorderColor, "disabledCheckedThumb" to disabledCheckedThumbColor,
        "disabledCheckedTrack" to disabledCheckedTrackColor, "disabledUncheckedThumb" to disabledUncheckedThumbColor,
        "disabledUncheckedTrack" to disabledUncheckedTrackColor, "disabledUncheckedBorder" to disabledUncheckedBorderColor,
    )
}

@Composable
fun sliderStyle(): Map<String, Any> = SliderDefaults.colors().run {
    colors(
        "thumb" to thumbColor, "activeTrack" to activeTrackColor, "inactiveTrack" to inactiveTrackColor,
        "activeTick" to activeTickColor, "inactiveTick" to inactiveTickColor, "disabledThumb" to disabledThumbColor,
        "disabledActiveTrack" to disabledActiveTrackColor, "disabledInactiveTrack" to disabledInactiveTrackColor,
        "disabledInactiveTick" to disabledInactiveTickColor,
    ) + mapOf("trackStopIndicatorSize" to dp(SliderDefaults.TrackStopIndicatorSize))
}

@Composable
fun linearProgressStyle(): Map<String, Any> = colors(
    "indicator" to ProgressIndicatorDefaults.linearColor, "track" to ProgressIndicatorDefaults.linearTrackColor,
) + mapOf(
    "strokeCap" to cap(ProgressIndicatorDefaults.LinearStrokeCap),
    "gap" to dp(ProgressIndicatorDefaults.LinearIndicatorTrackGapSize),
    "stopIndicatorSize" to dp(ProgressIndicatorDefaults.LinearTrackStopIndicatorSize),
)

@Composable
fun circularProgressStyle(): Map<String, Any> = colors(
    "indicator" to ProgressIndicatorDefaults.circularColor,
    "track" to ProgressIndicatorDefaults.circularDeterminateTrackColor,
) + mapOf(
    "strokeWidth" to dp(ProgressIndicatorDefaults.CircularStrokeWidth),
    "strokeCap" to cap(ProgressIndicatorDefaults.CircularDeterminateStrokeCap),
    "gap" to dp(ProgressIndicatorDefaults.CircularIndicatorTrackGapSize),
)

@Composable
fun textFieldStyle(outlined: Boolean): Map<String, Any> =
    (if (outlined) OutlinedTextFieldDefaults.colors() else TextFieldDefaults.colors()).run {
        colors(
            "focusedContainer" to focusedContainerColor, "unfocusedContainer" to unfocusedContainerColor,
            "disabledContainer" to disabledContainerColor, "focusedIndicator" to focusedIndicatorColor,
            "unfocusedIndicator" to unfocusedIndicatorColor, "disabledIndicator" to disabledIndicatorColor,
            "focusedPlaceholder" to focusedPlaceholderColor, "unfocusedPlaceholder" to unfocusedPlaceholderColor,
            "disabledPlaceholder" to disabledPlaceholderColor, "cursor" to cursorColor,
        )
    }

@Composable
fun filterChipStyle(states: Set<String>): Map<String, Any> {
    val enabled = "disabled" !in states
    val selected = "selected" in states
    val style = FilterChipDefaults.filterChipColors().run {
        colors(
            "container" to containerColor, "label" to labelColor, "disabledContainer" to disabledContainerColor,
            "disabledLabel" to disabledLabelColor, "selectedContainer" to selectedContainerColor,
            "disabledSelectedContainer" to disabledSelectedContainerColor, "selectedLabel" to selectedLabelColor,
            "selectedLeadingIcon" to selectedLeadingIconColor,
        )
    }
    return style + mapOf(
        "border" to border(FilterChipDefaults.filterChipBorder(enabled, selected)),
        "height" to dp(FilterChipDefaults.Height),
        "iconSize" to dp(FilterChipDefaults.IconSize),
    )
}

@Composable
fun segmentedStyle(): Map<String, Any> = SegmentedButtonDefaults.colors().run {
    colors(
        "activeContainer" to activeContainerColor, "activeContent" to activeContentColor,
        "activeBorder" to activeBorderColor, "inactiveContainer" to inactiveContainerColor,
        "inactiveContent" to inactiveContentColor, "inactiveBorder" to inactiveBorderColor,
        "disabledActiveContainer" to disabledActiveContainerColor, "disabledActiveContent" to disabledActiveContentColor,
        "disabledActiveBorder" to disabledActiveBorderColor, "disabledInactiveContainer" to disabledInactiveContainerColor,
        "disabledInactiveContent" to disabledInactiveContentColor, "disabledInactiveBorder" to disabledInactiveBorderColor,
    )
}
