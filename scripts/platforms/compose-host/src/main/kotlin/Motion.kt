// The way Compose moves a value along an arc, sampled from the public specs: `java … MotionKt FILE`.
@file:OptIn(ExperimentalAnimationSpecApi::class)

import androidx.compose.animation.core.ArcAnimationSpec
import androidx.compose.animation.core.ArcMode
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.ExperimentalAnimationSpecApi
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.TargetBasedAnimation
import androidx.compose.animation.core.VectorConverter
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import java.io.File

private const val DURATION = 1000
private const val STEPS = 20

private val modes = mapOf("above" to ArcMode.ArcAbove, "below" to ArcMode.ArcBelow, "linear" to ArcMode.ArcLinear)
private val easings = mapOf<String, Easing>("linear" to LinearEasing, "standard" to CubicBezierEasing(0.2f, 0f, 0f, 1f))

private fun <T> samples(animation: TargetBasedAnimation<T, *>, numbers: (T) -> List<Float>) = (0..STEPS).map { step ->
    numbers(animation.getValueFromNanos(step * DURATION * 1_000_000L / STEPS)).map { number(it) }
}

/** The places of a point that starts at the origin. */
private fun point(mode: ArcMode, easing: Easing, to: Offset) =
    samples(TargetBasedAnimation(ArcAnimationSpec(mode, DURATION, 0, easing), Offset.VectorConverter, Offset.Zero, to)) { listOf(it.x, it.y) }

/** The left, top, right and bottom of a box. */
private fun box(mode: ArcMode, from: Rect, to: Rect) =
    samples(TargetBasedAnimation(ArcAnimationSpec(mode, DURATION, 0, LinearEasing), Rect.VectorConverter, from, to)) { listOf(it.left, it.top, it.right, it.bottom) }

fun main(args: Array<String>) {
    val ways = listOf(Offset(200f, 100f), Offset(100f, 200f), Offset(-200f, 100f), Offset(200f, -100f), Offset(-200f, -100f), Offset(100f, 100f), Offset(150f, 0f), Offset(300f, 5f))
    val points = modes.flatMap { (name, mode) -> ways.map { to -> mapOf("mode" to name, "easing" to "linear", "to" to listOf(number(to.x), number(to.y)), "samples" to point(mode, LinearEasing, to)) } } +
        mapOf("mode" to "above", "easing" to "standard", "to" to listOf(200, 100), "samples" to point(ArcMode.ArcAbove, easings.getValue("standard"), Offset(200f, 100f)))
    val (from, to) = Rect(0f, 0f, 100f, 50f) to Rect(200f, 100f, 260f, 220f)
    val boxes = modes.map { (name, mode) -> mapOf("mode" to name, "from" to listOf(0, 0, 100, 50), "to" to listOf(200, 100, 260, 220), "samples" to box(mode, from, to)) }
    File(args[0]).writeText(json(mapOf("points" to points, "boxes" to boxes)))
}
