// The cases of the sliders beside the plain one: a slider that stops at steps, one that stands
// upright, one whose track starts at its centre, and the slider with two handles.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.width
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.RangeSlider
import androidx.compose.material3.Slider
import androidx.compose.material3.SliderDefaults
import androidx.compose.material3.SliderState
import androidx.compose.material3.VerticalSlider
import androidx.compose.material3.rememberRangeSliderState
import androidx.compose.material3.rememberSliderState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

private const val STEPS = 3
private val states = listOf(emptyList(), listOf("disabled"))

private fun numbers(value: Double, vararg more: Pair<String, Number>) = mapOf<String, Number>("value" to value, "minimum" to 0, "maximum" to 1) + more

private fun slider(
    variant: String?,
    form: String?,
    source: String,
    numbers: Map<String, Number>,
    upright: Boolean = false,
    make: @Composable (enabled: Boolean) -> Unit,
) = Spec(
    kind = if ("start" in numbers) "range-slider" else "slider",
    variant = variant,
    form = form,
    source = source,
    states = states,
    width = WIDE.takeIf { !upright },
    height = WIDE.takeIf { upright },
    numbers = numbers,
    style = { sliderStyle() + mapOf("tickSize" to number(SliderDefaults.TickSize.value)) },
    build = { now, _ -> make("disabled" !in now) },
)

@Composable
private fun state(value: Float, steps: Int = 0): SliderState = rememberSliderState(value, steps)

private fun upright(form: String?, value: Float, steps: Int, reversed: Boolean) = slider(
    if (reversed) "vertical-reversed" else "vertical", form, "VerticalSlider", numbers(value.toDouble()) + if (steps > 0) mapOf("steps" to steps) else emptyMap(), upright = true,
) { enabled ->
    VerticalSlider(state(value, steps), {}, Modifier.height(WIDE.dp), enabled = enabled, topToBottom = !reversed)
}

private fun centered(form: String?, value: Float) = slider("centered", form, "Slider(track = SliderDefaults.CenteredTrack)", numbers(value.toDouble())) { enabled ->
    val state = state(value)
    Slider(state, {}, wide, enabled = enabled, track = { SliderDefaults.CenteredTrack(it, enabled = enabled) })
}

private fun range(form: String?, steps: Int) = slider(null, form, "RangeSlider", numbers(0.75, "start" to 0.25) + if (steps > 0) mapOf("steps" to steps) else emptyMap()) { enabled ->
    RangeSlider(rememberRangeSliderState(0.25f, 0.75f, steps), {}, wide, enabled = enabled)
}

val sliderSpecs: List<Spec> = listOf(
    slider(null, "steps", "Slider(steps = $STEPS)", numbers(0.25, "steps" to STEPS)) { enabled -> Slider(0.25f, {}, wide, enabled, steps = STEPS) },
    upright(null, 0.25f, 0, false),
    upright("steps", 0.25f, STEPS, false),
    upright(null, 0.25f, 0, true),
    centered(null, 0.75f),
    centered("before", 0.25f),
    range(null, 0),
    range("steps", STEPS),
)
