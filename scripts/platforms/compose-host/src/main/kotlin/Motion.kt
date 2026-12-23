// The way Compose moves a value along an arc, sampled from the public specs, and the veil of a
// transition, read from the pictures of a scene: `java … MotionKt FILE`.
@file:OptIn(ExperimentalAnimationSpecApi::class, ExperimentalAnimationApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalAnimationApi
import androidx.compose.animation.core.ArcAnimationSpec
import androidx.compose.animation.core.ArcMode
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.ExperimentalAnimationSpecApi
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.TargetBasedAnimation
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.unveilIn
import androidx.compose.animation.veilOut
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.Image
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

/** The red of a pixel of the content and of one beside it, every 40 ms after a change to or
 * from `shown`: the content and the box around it are white. */
private fun veil(shown: Boolean, enter: EnterTransition, exit: ExitTransition): List<List<Int>> {
    val state = MutableTransitionState(!shown)
    val scene = ImageComposeScene(width = 80, height = 80, coroutineContext = Dispatchers.Unconfined) {
        Box(Modifier.fillMaxSize().background(Color.White)) {
            AnimatedVisibility(state, enter = enter, exit = exit) { Box(Modifier.size(40.dp).background(Color.White)) }
        }
    }
    try {
        scene.render(0)
        state.targetState = shown
        // The transition begins at the first frame after the one that finds the change.
        scene.render(0)
        return (0..12).map { step ->
            val pixels = Bitmap.makeFromImage(scene.render(step * 40_000_000L))
            listOf(20, 60).map { pixels.getColor(it, it) shr 16 and 0xff }
        }
    } finally {
        scene.close()
    }
}

private fun veils() = listOf(false, true).flatMap { parent ->
    listOf(
        mapOf("phase" to "enter", "matchParentSize" to parent, "samples" to veil(true, unveilIn(matchParentSize = parent), ExitTransition.None)),
        mapOf("phase" to "exit", "matchParentSize" to parent, "samples" to veil(false, EnterTransition.None, veilOut(matchParentSize = parent))),
    )
}

fun main(args: Array<String>) {
    val ways = listOf(Offset(200f, 100f), Offset(100f, 200f), Offset(-200f, 100f), Offset(200f, -100f), Offset(-200f, -100f), Offset(100f, 100f), Offset(150f, 0f), Offset(300f, 5f))
    val points = modes.flatMap { (name, mode) -> ways.map { to -> mapOf("mode" to name, "easing" to "linear", "to" to listOf(number(to.x), number(to.y)), "samples" to point(mode, LinearEasing, to)) } } +
        mapOf("mode" to "above", "easing" to "standard", "to" to listOf(200, 100), "samples" to point(ArcMode.ArcAbove, easings.getValue("standard"), Offset(200f, 100f)))
    val (from, to) = Rect(0f, 0f, 100f, 50f) to Rect(200f, 100f, 260f, 220f)
    val boxes = modes.map { (name, mode) -> mapOf("mode" to name, "from" to listOf(0, 0, 100, 50), "to" to listOf(200, 100, 260, 220), "samples" to box(mode, from, to)) }
    File(args[0]).writeText(json(mapOf("points" to points, "boxes" to boxes, "veils" to veils())))
}
