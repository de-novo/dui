// The cases of the expressive progress indicators: the wavy ones, and the loading indicator,
// whose shape turns into the next one of a list. The shapes themselves are facts: Material
// gives them as cubic curves.
@file:OptIn(ExperimentalMaterial3ExpressiveApi::class, ExperimentalMaterial3Api::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.CircularWavyProgressIndicator
import androidx.compose.material3.ContainedLoadingIndicator
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.LinearWavyProgressIndicator
import androidx.compose.material3.LoadingIndicator
import androidx.compose.material3.LoadingIndicatorDefaults
import androidx.compose.material3.WavyProgressIndicatorDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshDefaults
import androidx.compose.material3.pulltorefresh.PullToRefreshState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.unit.dp
import androidx.graphics.shapes.Morph
import androidx.graphics.shapes.RoundedPolygon
import androidx.compose.ui.platform.LocalDensity

private fun known(value: Double) = mapOf<String, Number>("value" to value, "minimum" to 0, "maximum" to 1)

/** A stroke's width in dp: the defaults give it in the pixels of the scene. */
private fun width(stroke: Stroke, density: Float) = number(stroke.width / density)

@Composable
private fun wavyStyle(linear: Boolean): Map<String, Any> = WavyProgressIndicatorDefaults.run {
    val density = LocalDensity.current.density
    colors("indicator" to indicatorColor, "track" to trackColor) + mapOf(
        "strokeWidth" to width(if (linear) linearIndicatorStroke else circularIndicatorStroke, density),
        "trackWidth" to width(if (linear) linearTrackStroke else circularTrackStroke, density),
        "wavelength" to number((if (linear) LinearDeterminateWavelength else CircularWavelength).value),
        "gap" to number((if (linear) LinearIndicatorTrackGapSize else CircularIndicatorTrackGapSize).value),
        "stopIndicatorSize" to number(LinearTrackStopIndicatorSize.value),
        "amplitude" to listOf(0f, 0.05f, 0.1f, 0.11f, 0.5f, 0.94f, 0.95f, 1f).associate { "$it" to number(indicatorAmplitude(it)) },
    )
}

/** @param amplitude what the app says about the height of the waves, instead of Compose */
private fun wavy(linear: Boolean, form: String?, value: Double, amplitude: (Float) -> Float = WavyProgressIndicatorDefaults.indicatorAmplitude) = Spec(
    kind = if (linear) "progress-bar" else "progress-ring",
    variant = "wavy",
    form = form,
    source = if (linear) "LinearWavyProgressIndicator" else "CircularWavyProgressIndicator",
    style = { wavyStyle(linear) },
    width = WIDE.takeIf { linear },
    states = listOf(emptyList()),
    numbers = known(value) + if (form == "flat") mapOf("flat" to 1) else emptyMap(),
    build = { _, _ ->
        if (linear) LinearWavyProgressIndicator({ value.toFloat() }, wide, amplitude = amplitude)
        else CircularWavyProgressIndicator({ value.toFloat() }, amplitude = amplitude)
    },
)

/** The cubic curves between two shapes, each as its eight coordinates. */
private fun curves(from: RoundedPolygon, to: RoundedPolygon, at: Float): List<List<Double>> =
    Morph(from.normalized(), to.normalized()).asCubics(at).map { it.run { listOf(anchor0X, anchor0Y, control0X, control0Y, control1X, control1Y, anchor1X, anchor1Y) }.map(::number) }

private fun morph(shapes: List<RoundedPolygon>) = mapOf("from" to curves(shapes[0], shapes[1], 0f), "to" to curves(shapes[0], shapes[1], 1f))

@Composable
private fun loadingStyle(): Map<String, Any> = LoadingIndicatorDefaults.run {
    colors("indicator" to indicatorColor, "containedIndicator" to containedIndicatorColor, "containedContainer" to containedContainerColor) + mapOf(
        "size" to number(ContainerWidth.value), "indicatorSize" to number(IndicatorSize.value),
        "determinate" to morph(DeterminateIndicatorPolygons), "indeterminate" to morph(IndeterminateIndicatorPolygons),
    )
}

private fun loading(contained: Boolean, form: String?, value: Double?) = Spec(
    kind = "progress-ring",
    variant = if (contained) "morphing-contained" else "morphing",
    form = form,
    source = if (contained) "ContainedLoadingIndicator" else "LoadingIndicator",
    style = { loadingStyle() },
    states = listOf(if (value == null) listOf("indeterminate") else emptyList()),
    numbers = value?.let(::known) ?: emptyMap(),
    // Without a value the shape moves on and on: its first moment is what a still picture has.
    frames = if (value == null) 0 else FRAMES,
    build = { _, _ ->
        val progress = value?.toFloat()
        when {
            contained && progress != null -> ContainedLoadingIndicator({ progress })
            contained -> ContainedLoadingIndicator()
            progress != null -> LoadingIndicator({ progress })
            else -> LoadingIndicator()
        }
    },
)

/** A pull that has reached its full distance, as one has while the content refreshes. */
private object Pulled : PullToRefreshState {
    override val distanceFraction = 1f
    override val isAnimating = false
    override suspend fun animateToThreshold() = Unit
    override suspend fun animateToHidden() = Unit
    override suspend fun snapTo(targetValue: Float) = Unit
}

private val pull = Spec(
    kind = "refresh-indicator",
    variant = "morphing",
    source = "PullToRefreshDefaults.LoadingIndicator",
    states = listOf(listOf("indeterminate")),
    frames = 0,
    style = { PullToRefreshDefaults.run { colors("container" to loadingIndicatorContainerColor, "indicator" to loadingIndicatorColor) + mapOf("elevation" to number(LoadingIndicatorElevation.value)) } },
    width = WIDE,
    // Where `PullToRefreshBox` puts it: over the content, at the middle of its top edge.
    build = { _, _ ->
        Box(Modifier.size(WIDE.dp)) {
            PullToRefreshDefaults.LoadingIndicator(Pulled, isRefreshing = true, modifier = Modifier.align(Alignment.TopCenter).part("disc"))
        }
    },
)

val progressSpecs: List<Spec> = listOf(true, false).flatMap { listOf(wavy(it, null, 0.4), wavy(it, "low", 0.05), wavy(it, "most", 0.94), wavy(it, "flat", 0.4) { 0f }) } +
    listOf(false, true).flatMap { contained -> listOf(loading(contained, null, null), loading(contained, "known", 0.3), loading(contained, "full", 1.0)) } + pull
