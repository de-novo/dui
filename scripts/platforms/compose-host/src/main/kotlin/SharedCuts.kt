// Where a shared element that fades cuts off what its content paints outside of it.
@file:OptIn(ExperimentalComposeUiApi::class, ExperimentalSharedTransitionApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope.ResizeMode
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.animation.fadeIn
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap

private const val DURATION = 1000
private val from = Rect(120f, 100f, 160f, 140f)
private val to = Rect(100f, 100f, 180f, 140f)

/** The painted part of the row and of the column through the middle of the box, half way and
 * after it. The content is a red box that reaches 40 and 20 over the sides of the last box. */
private fun painted(enter: EnterTransition, mode: ResizeMode): Map<String, Any?> {
    val shown = listOf(MutableTransitionState(true), MutableTransitionState(false))
    val scene = ImageComposeScene(width = 280, height = 240, coroutineContext = Dispatchers.Unconfined) {
        SharedTransitionLayout(Modifier.fillMaxSize().background(Color.White)) {
            listOf(from, to).forEachIndexed { index, box ->
                AnimatedVisibility(shown[index], enter = EnterTransition.None, exit = ExitTransition.None) {
                    val along = BoundsTransform { _, _ -> tween(DURATION, easing = LinearEasing) }
                    val shared = Modifier.sharedBounds(rememberSharedContentState("box"), this@AnimatedVisibility, enter, ExitTransition.None, along, mode)
                    Box(Modifier.offset(box.left.dp, box.top.dp).then(shared).size(box.width.dp, box.height.dp), Alignment.Center) {
                        if (index == 1) Box(Modifier.requiredSize(160.dp, 80.dp).background(Color.Red))
                    }
                }
            }
        }
    }
    try {
        scene.render(0)
        shown[0].targetState = false
        shown[1].targetState = true
        // The animations start on the frame after the one that lays the new box out.
        repeat(3) { scene.render(0) }
        return mapOf("half" to DURATION / 2, "after" to DURATION + 100).mapValues { (_, ms) ->
            val picture = Bitmap.makeFromImage(scene.render(ms * 1_000_000L))
            mapOf("row" to picture.painted(0 until 280) { it to 120 }, "column" to picture.painted(0 until 240) { 140 to it })
        }
    } finally {
        scene.close()
    }
}

fun sharedCuts(): Map<String, Any?> {
    val fading = fadeIn(tween(DURATION, easing = LinearEasing))
    val scaled = ResizeMode.scaleToBounds(ContentScale.FillWidth, Alignment.Center)
    return mapOf(
        "scaled" to painted(EnterTransition.None, scaled),
        "scaled fadeIn" to painted(fading, scaled),
        "scaled to the bounds fadeIn" to painted(fading, ResizeMode.scaleToBounds(ContentScale.FillBounds, Alignment.Center)),
        "laid out fadeIn" to painted(fading, ResizeMode.RemeasureToBounds),
    )
}
