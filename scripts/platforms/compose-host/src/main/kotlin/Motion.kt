// The way Compose moves a value along an arc, sampled from the public specs, and the veil of a
// transition, read from the pictures of a scene: `java … MotionKt FILE`.
@file:OptIn(ExperimentalAnimationSpecApi::class, ExperimentalAnimationApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedContent
import androidx.compose.animation.AnimatedContentTransitionScope.SlideDirection
import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalAnimationApi
import androidx.compose.animation.SizeTransform
import androidx.compose.animation.core.ArcAnimationSpec
import androidx.compose.animation.core.ArcMode
import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.animation.core.Easing
import androidx.compose.animation.core.ExperimentalAnimationSpecApi
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.TargetBasedAnimation
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.togetherWith
import androidx.compose.animation.unveilIn
import androidx.compose.animation.veilOut
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.basicMarquee
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalLayoutDirection
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.dp
import java.io.File
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.Image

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

/** Which column of its content a marquee shows at one place, every 50 ms: the red of a column is
 * twice its number, and the space between the copies is blue. The content is 120 wide, its box
 * 60, and the place 30 from the edge where the content starts. */
private fun marquee(direction: LayoutDirection, velocity: Int): List<Number?> {
    val scene = ImageComposeScene(width = 60, height = 20, coroutineContext = Dispatchers.Unconfined) {
        CompositionLocalProvider(LocalLayoutDirection provides direction) {
            Box(Modifier.fillMaxSize().background(Color.Blue)) {
                Canvas(Modifier.basicMarquee(iterations = 2, repeatDelayMillis = 200, initialDelayMillis = 100, velocity = velocity.dp).requiredSize(120.dp, 20.dp)) {
                    repeat(120) { drawRect(Color(2 * it, 0, 0), Offset(it.toFloat(), 0f), Size(1f, size.height)) }
                }
            }
        }
    }
    try {
        scene.render(0)
        return (0..32).map { step ->
            val color = Bitmap.makeFromImage(scene.render(step * 50_000_000L)).getColor(30, 10)
            if (color and 0xff > 0) null else (color shr 16 and 0xff) / 2f
        }
    } finally {
        scene.close()
    }
}

/** Where the first content and the next one begin in their container, in its slide direction,
 * every 30 ms of a change that slides them: `sizes` has those of the two. Both have the full
 * width or height across it, and each draws its own half of that. */
private fun slides(towards: String, alignment: Alignment, sizes: List<Int>, resizes: Boolean): Map<String, List<Int?>> {
    val state = MutableTransitionState(0)
    val across = towards == "Up" || towards == "Down"
    val start = 150
    val direction = mapOf("Left" to SlideDirection.Left, "Right" to SlideDirection.Right, "Up" to SlideDirection.Up, "Down" to SlideDirection.Down).getValue(towards)
    val spec = tween<IntOffset>(300, easing = LinearEasing)
    val scene = ImageComposeScene(width = 400, height = 400, coroutineContext = Dispatchers.Unconfined) {
        Box(Modifier.fillMaxSize().background(Color.Black)) {
            rememberTransition(state).AnimatedContent(
                Modifier.offset(start.dp, start.dp),
                transitionSpec = {
                    (slideIntoContainer(direction, spec) togetherWith slideOutOfContainer(direction, spec)) using
                        (if (resizes) SizeTransform(clip = false) { _, _ -> tween(300, easing = LinearEasing) } else null)
                },
                contentAlignment = alignment,
            ) { index ->
                val length = sizes[index].dp
                Canvas(if (across) Modifier.size(20.dp, length) else Modifier.size(length, 20.dp)) {
                    val half = if (across) Size(10f, size.height) else Size(size.width, 10f)
                    val from = if (index == 0) Offset.Zero else if (across) Offset(10f, 0f) else Offset(0f, 10f)
                    drawRect(if (index == 0) Color.Red else Color.Green, from, half)
                }
            }
        }
    }
    try {
        scene.render(0)
        state.targetState = 1
        scene.render(0)
        val seen = (0..9).map { step ->
            val pixels = Bitmap.makeFromImage(scene.render(step * 30_000_000L))
            listOf(5, 15).map { row ->
                (0 until 400).firstOrNull { place -> (if (across) pixels.getColor(start + row, place) else pixels.getColor(place, start + row)) and 0xffffff != 0 }?.minus(start)
            }
        }
        return mapOf("goes" to seen.map { it[0] }, "comes" to seen.map { it[1] })
    } finally {
        scene.close()
    }
}

private fun slides() = listOf("Left", "Right", "Up", "Down").flatMap { towards ->
    listOf("TopStart" to Alignment.TopStart, "Center" to Alignment.Center).flatMap { (name, alignment) ->
        listOf(false, true).map { resizes ->
            val sizes = listOf(40, 100)
            mapOf("towards" to towards, "contentAlignment" to name, "resizes" to resizes, "sizes" to sizes) + slides(towards, alignment, sizes, resizes)
        }
    }
}

fun main(args: Array<String>) {
    val ways = listOf(Offset(200f, 100f), Offset(100f, 200f), Offset(-200f, 100f), Offset(200f, -100f), Offset(-200f, -100f), Offset(100f, 100f), Offset(150f, 0f), Offset(300f, 5f))
    val points = modes.flatMap { (name, mode) -> ways.map { to -> mapOf("mode" to name, "easing" to "linear", "to" to listOf(number(to.x), number(to.y)), "samples" to point(mode, LinearEasing, to)) } } +
        mapOf("mode" to "above", "easing" to "standard", "to" to listOf(200, 100), "samples" to point(ArcMode.ArcAbove, easings.getValue("standard"), Offset(200f, 100f)))
    val (from, to) = Rect(0f, 0f, 100f, 50f) to Rect(200f, 100f, 260f, 220f)
    val boxes = modes.map { (name, mode) -> mapOf("mode" to name, "from" to listOf(0, 0, 100, 50), "to" to listOf(200, 100, 260, 220), "samples" to box(mode, from, to)) }
    File(args[0]).writeText(json(mapOf("points" to points, "boxes" to boxes, "veils" to veils(), "slides" to slides(), "shared" to sharedElements(), "sharedOverlays" to sharedOverlays(), "sharedNesting" to sharedNesting(), "layerCuts" to layerCuts(), "fadeCuts" to fadeCuts(), "sharedCuts" to sharedCuts(), "squeezed" to squeezed(), "lookahead" to lookahead(), "marquees" to mapOf("ltr" to marquee(LayoutDirection.Ltr, 200), "rtl" to marquee(LayoutDirection.Rtl, 200), "back" to marquee(LayoutDirection.Ltr, -200)))))
}
