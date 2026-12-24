// What belongs together while shared elements move: the overlay and the layout it lies in, and
// an element inside another one.
@file:OptIn(ExperimentalSharedTransitionApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.AnimatedVisibilityScope
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.SharedTransitionScope.ResizeMode
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.snapshots.Snapshot
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.Image

private const val HALF_WAY = 500_000_000L

/** The clip of a nested element may be that of the frame before, by the order in which Compose
 * visits the elements. So the elements read this count, and are painted again where they are. */
private val paints = mutableIntStateOf(0)
private fun Modifier.painted(color: Color) = drawBehind { drawRect(color, alpha = if (paints.intValue < 0) 0f else 1f) }
private val linearly = BoundsTransform { _, _ -> tween(1000, easing = LinearEasing) }

/** The scene half way from its first screen to its second one. `screen` draws one of them in
 * the layout that `around` gives a place. */
private fun halfWay(around: @Composable (@Composable (Modifier) -> Unit) -> Unit, screen: @Composable SharedTransitionScope.(AnimatedVisibilityScope, Int) -> Unit): Bitmap {
    val shown = listOf(MutableTransitionState(true), MutableTransitionState(false))
    val scene = ImageComposeScene(width = 200, height = 200, coroutineContext = Dispatchers.Unconfined) {
        around { modifier ->
            SharedTransitionLayout(modifier) {
                shown.forEachIndexed { index, state ->
                    AnimatedVisibility(state, enter = EnterTransition.None, exit = ExitTransition.None) { screen(this, index) }
                }
            }
        }
    }
    try {
        scene.render(0)
        shown[0].targetState = false
        shown[1].targetState = true
        repeat(2) { scene.render(0) }
        repeat(3) {
            scene.render(HALF_WAY)
            paints.intValue += 1
            Snapshot.sendApplyNotifications()
        }
        return Bitmap.makeFromImage(scene.render(HALF_WAY))
    } finally {
        scene.close()
    }
}

private fun Bitmap.colorAt(x: Int, y: Int) = "#%06x".format(getColor(x, y) and 0xffffff)

/** A red element of 40 by 40 goes from the left to the right in a layout of 100 by 60, over a
 * blue box in it. A green box after the layout covers its right half. */
private fun inLayout(more: Modifier): Map<String, Any?> {
    val picture = halfWay({ layout ->
        Box(Modifier.fillMaxSize().background(Color.White)) {
            layout(Modifier.offset(20.dp, 20.dp).then(more).size(100.dp, 60.dp))
            Box(Modifier.offset(90.dp, 40.dp).size(60.dp).background(Color.Green))
        }
    }) { visibility, index ->
        Box(Modifier.fillMaxSize()) {
            val red = Modifier.offset((20 + index * 40).dp, 40.dp).sharedElement(rememberSharedContentState("red"), visibility, linearly)
            Box(red.requiredSize(40.dp).background(Color.Red))
            Box(Modifier.offset(30.dp, 30.dp).size(60.dp, 30.dp).background(Color.Blue))
        }
    }
    // The element is at 60, 60 of the scene, and the layout ends at 80 below.
    return mapOf("overBlue" to (70 to 70), "belowTheLayout" to (70 to 90), "underGreen" to (95 to 70), "greenBelow" to (95 to 90), "blue" to (55 to 70)).mapValues { (_, at) -> picture.colorAt(at.first, at.second) }
}

/** A red box with a cut goes 40 to the right and down, and in its corner a green one that is
 * shared too. A number is the radius of a cut of its own. The answer is where green begins and ends in some rows. */
private fun inElement(outer: Int?, inner: Int?): List<List<Int>?> {
    val picture = halfWay({ layout -> layout(Modifier.fillMaxSize().background(Color.White)) }) { visibility, index ->
        val start = (20 + index * 40).dp
        val keys = listOf("outer", "inner").map { rememberSharedContentState(it) }
        val moving = if (outer == null) {
            Modifier.sharedBounds(keys[0], visibility, EnterTransition.None, ExitTransition.None, linearly, ResizeMode.RemeasureToBounds)
        } else {
            Modifier.sharedBounds(keys[0], visibility, EnterTransition.None, ExitTransition.None, linearly, ResizeMode.RemeasureToBounds, clipInOverlayDuringTransition = OverlayClip(RoundedCornerShape(outer.dp)))
        }
        Box(Modifier.offset(start, start).then(moving).requiredSize(80.dp).painted(Color.Red)) {
            val own = if (inner == null) Modifier.sharedElement(keys[1], visibility, linearly) else Modifier.sharedElement(keys[1], visibility, linearly, clipInOverlayDuringTransition = OverlayClip(RoundedCornerShape(inner.dp)))
            Box(Modifier.offset(50.dp, 50.dp).then(own).requiredSize(40.dp).painted(Color.Green))
        }
    }
    // The outer one is at 40, 40 and the inner one at 90, 90.
    return listOf(91, 95, 100, 105, 110, 115, 119, 125).map { row ->
        val green = (0 until 200).filter { picture.colorAt(it, row) == "#00ff00" }
        if (green.isEmpty()) null else listOf(green.first(), green.last())
    }
}

fun sharedNesting(): Map<String, Any?> {
    val half = Modifier.graphicsLayer { alpha = 0.5f }
    val layouts = listOf(Triple(1, false, Modifier), Triple(0.5, false, half), Triple(1, true, Modifier.clipToBounds()))
    val clips = listOf(null to null, 24 to null, 24 to 8, null to 8)
    return mapOf(
        "layouts" to layouts.map { (opacity, clips, more) -> mapOf("opacity" to opacity, "clips" to clips) + inLayout(more) },
        "elements" to clips.map { (outer, inner) -> mapOf("outer" to outer, "inner" to inner, "green" to inElement(outer, inner)) },
    )
}
