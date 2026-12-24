// Controls with parts that the app gives a color of its own, through the `colors` of the composable.
// Each case names the composable with its arguments and colors, as the converter reads them.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.width
import androidx.compose.material3.AssistChip
import androidx.compose.material3.AssistChipDefaults
import androidx.compose.material3.Checkbox
import androidx.compose.material3.CheckboxDefaults
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FilterChip
import androidx.compose.material3.FilterChipDefaults
import androidx.compose.material3.ListItem
import androidx.compose.material3.ListItemDefaults
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.OutlinedTextFieldDefaults
import androidx.compose.material3.RadioButton
import androidx.compose.material3.RadioButtonDefaults
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.Switch
import androidx.compose.material3.SwitchDefaults
import androidx.compose.material3.TextField
import androidx.compose.material3.TextFieldDefaults
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp

internal val blue = Color(0xff204080)
internal val red = Color(0xffc04020)
internal val green = Color(0xff208040)
internal val sand = Color(0xffffe8d0)

private fun bytes(color: Color) = listOf(color.red, color.green, color.blue, color.alpha).map { (it * 255).toInt() }

internal fun part(name: String, type: String, arguments: Map<String, Any?>, colors: String, inputs: Map<String, Color>, width: Int? = null, screen: Screen = Screen(), make: @Composable () -> Unit) = Spec(
    kind = "part",
    variant = name,
    source = "$type($colors: ${inputs.keys.joinToString()})",
    states = listOf(emptyList()),
    width = width,
    screen = screen,
    tree = mapOf(
        "type" to type,
        "arguments" to arguments,
        "facts" to inputs.map { (member, color) -> mapOf("path" to "androidx.compose.material3.$colors.$member", "value" to bytes(color)) } +
            listOfNotNull(width?.let { mapOf("path" to "androidx.compose.foundation.layout.SizeKt.width", "value" to it, "unit" to "dp") }),
    ),
    build = { _, _ -> make() },
)

private val rail = mapOf("thumbColor" to blue, "activeTrackColor" to red, "inactiveTrackColor" to sand)
private val room = Modifier.width(WIDE.dp)
private const val FIELD = 200
private const val LINE = 320

val partSpecs = listOf(
    part("slider", "Slider", mapOf("value" to 0.25, "onValueChange" to true), "SliderColors", rail, WIDE) {
        Slider(0.25f, {}, room, colors = SliderDefaults.colors(thumbColor = blue, activeTrackColor = red, inactiveTrackColor = sand))
    },
    part("slider_steps", "Slider", mapOf("value" to 0.5, "steps" to 3, "onValueChange" to true), "SliderColors", rail + mapOf("activeTickColor" to sand, "inactiveTickColor" to green), WIDE) {
        Slider(0.5f, {}, room, steps = 3, colors = SliderDefaults.colors(blue, red, sand, sand, green))
    },
    part("slider_off", "Slider", mapOf("value" to 0.25, "enabled" to false, "onValueChange" to true), "SliderColors",
        mapOf("thumbColor" to green, "disabledThumbColor" to blue, "disabledActiveTrackColor" to red, "disabledInactiveTrackColor" to sand), WIDE) {
        Slider(0.25f, {}, room, enabled = false, colors = SliderDefaults.colors(thumbColor = green, disabledThumbColor = blue, disabledActiveTrackColor = red, disabledInactiveTrackColor = sand))
    },
    part("switch_on", "Switch", mapOf("checked" to true, "onCheckedChange" to true), "SwitchColors", mapOf("checkedThumbColor" to sand, "checkedTrackColor" to red, "checkedBorderColor" to blue, "uncheckedThumbColor" to green)) {
        Switch(true, {}, colors = SwitchDefaults.colors(checkedThumbColor = sand, checkedTrackColor = red, checkedBorderColor = blue, uncheckedThumbColor = green))
    },
    part("switch_off", "Switch", mapOf("checked" to false, "onCheckedChange" to true), "SwitchColors", mapOf("uncheckedThumbColor" to red, "uncheckedTrackColor" to sand, "uncheckedBorderColor" to blue, "checkedThumbColor" to green)) {
        Switch(false, {}, colors = SwitchDefaults.colors(uncheckedThumbColor = red, uncheckedTrackColor = sand, uncheckedBorderColor = blue, checkedThumbColor = green))
    },
    part("checkbox_on", "Checkbox", mapOf("checked" to true, "onCheckedChange" to true), "CheckboxColors", mapOf("checkedBoxColor" to red, "checkedBorderColor" to red, "checkedCheckmarkColor" to sand)) {
        Checkbox(true, {}, colors = CheckboxDefaults.colors(checkedColor = red, checkmarkColor = sand))
    },
    part("checkbox_off", "Checkbox", mapOf("checked" to false, "onCheckedChange" to true), "CheckboxColors", mapOf("uncheckedBorderColor" to blue)) {
        Checkbox(false, {}, colors = CheckboxDefaults.colors(uncheckedColor = blue))
    },
    part("radio_on", "RadioButton", mapOf("selected" to true, "onClick" to true), "RadioButtonColors", mapOf("selectedColor" to red, "unselectedColor" to green)) {
        RadioButton(true, {}, colors = RadioButtonDefaults.colors(selectedColor = red, unselectedColor = green))
    },
    part("radio_off", "RadioButton", mapOf("selected" to false, "onClick" to true), "RadioButtonColors", mapOf("selectedColor" to red, "unselectedColor" to green)) {
        RadioButton(false, {}, colors = RadioButtonDefaults.colors(selectedColor = red, unselectedColor = green))
    },
    // Without a callback a composable takes no room for a finger.
    part("switch_shown", "Switch", mapOf("checked" to true, "onCheckedChange" to null), "SwitchColors", mapOf("checkedTrackColor" to red)) {
        Switch(true, null, colors = SwitchDefaults.colors(checkedTrackColor = red))
    },
    part("checkbox_shown", "Checkbox", mapOf("checked" to true, "onCheckedChange" to null), "CheckboxColors", mapOf("checkedBoxColor" to red, "checkedBorderColor" to red)) {
        Checkbox(true, null, colors = CheckboxDefaults.colors(checkedColor = red))
    },
    part("radio_shown", "RadioButton", mapOf("selected" to true, "onClick" to null), "RadioButtonColors", mapOf("selectedColor" to red)) {
        RadioButton(true, null, colors = RadioButtonDefaults.colors(selectedColor = red))
    },
    part("chip", "FilterChip", mapOf("selected" to false, "label" to "Chip", "onClick" to true), "SelectableChipColors", mapOf("labelColor" to red, "selectedLabelColor" to green)) {
        FilterChip(false, {}, { Label("Chip") }, colors = FilterChipDefaults.filterChipColors(labelColor = red, selectedLabelColor = green))
    },
    part("field", "TextField", mapOf("value" to "Text", "label" to "Name", "supportingText" to "More", "onValueChange" to true), "TextFieldColors",
        mapOf("unfocusedLabelColor" to red, "unfocusedSupportingTextColor" to green, "unfocusedIndicatorColor" to blue, "focusedLabelColor" to sand), FIELD) {
        TextField("Text", {}, Modifier.width(FIELD.dp), label = { Label("Name") }, supportingText = { Label("More") },
            colors = TextFieldDefaults.colors(unfocusedLabelColor = red, unfocusedSupportingTextColor = green, unfocusedIndicatorColor = blue, focusedLabelColor = sand))
    },
    part("field_outlined", "OutlinedTextField", mapOf("value" to "Text", "label" to "Name", "onValueChange" to true), "TextFieldColors",
        mapOf("unfocusedLabelColor" to red, "unfocusedIndicatorColor" to blue), FIELD) {
        OutlinedTextField("Text", {}, Modifier.width(FIELD.dp), label = { Label("Name") }, colors = OutlinedTextFieldDefaults.colors(unfocusedLabelColor = red, unfocusedBorderColor = blue))
    },
    part("field_hint", "TextField", mapOf("value" to "", "placeholder" to "Hint", "onValueChange" to true), "TextFieldColors", mapOf("unfocusedPlaceholderColor" to red), FIELD) {
        TextField("", {}, Modifier.width(FIELD.dp), placeholder = { Label("Hint") }, colors = TextFieldDefaults.colors(unfocusedPlaceholderColor = red))
    },
    part("field_error", "TextField", mapOf("value" to "Text", "label" to "Name", "supportingText" to "Wrong", "isError" to true, "onValueChange" to true), "TextFieldColors",
        mapOf("errorLabelColor" to red, "errorSupportingTextColor" to green, "errorIndicatorColor" to blue, "unfocusedLabelColor" to sand), FIELD) {
        TextField("Text", {}, Modifier.width(FIELD.dp), label = { Label("Name") }, supportingText = { Label("Wrong") }, isError = true,
            colors = TextFieldDefaults.colors(errorLabelColor = red, errorSupportingTextColor = green, errorIndicatorColor = blue, unfocusedLabelColor = sand))
    },
    part("field_affixes", "TextField", mapOf("value" to "Text", "label" to "Name", "prefix" to "$", "suffix" to "kg", "onValueChange" to true), "TextFieldColors",
        mapOf("unfocusedPrefixColor" to red, "unfocusedSuffixColor" to green), FIELD) {
        TextField("Text", {}, Modifier.width(FIELD.dp), label = { Label("Name") }, prefix = { Label("$") }, suffix = { Label("kg") },
            colors = TextFieldDefaults.colors(unfocusedPrefixColor = red, unfocusedSuffixColor = green))
    },
    part("field_affixes_plain", "OutlinedTextField", mapOf("value" to "", "placeholder" to "Hint", "prefix" to "$", "suffix" to "kg", "onValueChange" to true), "TextFieldColors",
        mapOf("unfocusedPrefixColor" to blue), FIELD) {
        OutlinedTextField("", {}, Modifier.width(FIELD.dp), placeholder = { Label("Hint") }, prefix = { Label("$") }, suffix = { Label("kg") },
            colors = OutlinedTextFieldDefaults.colors(unfocusedPrefixColor = blue))
    },
    part("field_affixes_empty", "TextField", mapOf("value" to "", "label" to "Name", "prefix" to "$", "suffix" to "kg", "onValueChange" to true), "TextFieldColors",
        mapOf("unfocusedPrefixColor" to blue), FIELD) {
        TextField("", {}, Modifier.width(FIELD.dp), label = { Label("Name") }, prefix = { Label("$") }, suffix = { Label("kg") },
            colors = TextFieldDefaults.colors(unfocusedPrefixColor = blue))
    },
    part("chip_icons", "AssistChip", mapOf("label" to "Chip", "leadingIcon" to "A", "trailingIcon" to "B", "onClick" to true), "ChipColors",
        mapOf("labelColor" to red, "leadingIconContentColor" to green, "trailingIconContentColor" to blue)) {
        AssistChip({}, { Label("Chip") }, leadingIcon = { Label("A") }, trailingIcon = { Label("B") },
            colors = AssistChipDefaults.assistChipColors(labelColor = red, leadingIconContentColor = green, trailingIconContentColor = blue))
    },
    part("chip_chosen", "FilterChip", mapOf("selected" to true, "label" to "Chip", "onClick" to true), "SelectableChipColors", mapOf("labelColor" to red, "selectedLabelColor" to green, "selectedContainerColor" to sand)) {
        FilterChip(true, {}, { Label("Chip") }, colors = FilterChipDefaults.filterChipColors(labelColor = red, selectedLabelColor = green, selectedContainerColor = sand))
    },
    part("list_item", "ListItem", mapOf("headlineContent" to "Item", "overlineContent" to "Over", "supportingContent" to "More", "leadingContent" to "A", "trailingContent" to "9"), "ListItemColors",
        mapOf("headlineColor" to red, "overlineColor" to green, "supportingTextColor" to blue, "leadingIconColor" to green, "trailingIconColor" to red), LINE) {
        ListItem({ Label("Item") }, Modifier.width(LINE.dp), { Label("Over") }, { Label("More") }, { Label("A") }, { Label("9") },
            ListItemDefaults.colors(headlineColor = red, overlineColor = green, supportingColor = blue, leadingIconColor = green, trailingIconColor = red))
    },
    part("top_bar", "TopAppBar", mapOf("title" to "Inbox", "subtitle" to "New"), "TopAppBarColors", mapOf("titleContentColor" to red, "subtitleContentColor" to green), LINE) {
        TopAppBar({ Label("Inbox") }, { Label("New") }, Modifier.width(LINE.dp), colors = TopAppBarDefaults.topAppBarColors(titleContentColor = red, subtitleContentColor = green))
    },
) + pickerPartSpecs
