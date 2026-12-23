// What covers a shared element half way: the colors of a scene at the middle of the element.
@file:OptIn(ExperimentalSharedTransitionApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope.OverlayClip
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
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.Shape
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.Image

private val names = mapOf(0xffffff to "white", 0xff0000 to "red", 0x00ff00 to "green", 0x0000ff to "blue")

private fun Bitmap.at(x: Int, y: Int) = getColor(x, y).and(0xffffff).let { names[it] ?: "#%06x".format(it) }

/** A red element that goes 40 to the right and down, and a green one that starts later in the
 * tree and stays, both shared. They lie in a half transparent box that cuts them off, under a
 * blue box. */
private fun half(overlay: Boolean, order: Float, clip: Shape?): Bitmap {
    val shown = listOf(MutableTransitionState(true), MutableTransitionState(false))
    val scene = ImageComposeScene(width = 200, height = 200, coroutineContext = Dispatchers.Unconfined) {
        SharedTransitionLayout(Modifier.fillMaxSize().background(Color.White)) {
            listOf(20, 60).forEachIndexed { index, start ->
                AnimatedVisibility(shown[index], enter = EnterTransition.None, exit = ExitTransition.None) {
                    Box(Modifier.size(90.dp).graphicsLayer { alpha = 0.5f }.clipToBounds()) {
                        val along = BoundsTransform { _, _ -> tween(1000, easing = LinearEasing) }
                        val cut = clip?.let { OverlayClip(it) }
                        val moving = rememberSharedContentState("moving")
                        val still = rememberSharedContentState("still")
                        val red = if (cut == null) {
                            Modifier.sharedElement(moving, this@AnimatedVisibility, along, renderInOverlayDuringTransition = overlay, zIndexInOverlay = order)
                        } else {
                            Modifier.sharedElement(moving, this@AnimatedVisibility, along, renderInOverlayDuringTransition = overlay, zIndexInOverlay = order, clipInOverlayDuringTransition = cut)
                        }
                        Box(Modifier.offset(start.dp, start.dp).then(red).requiredSize(60.dp).background(Color.Red))
                        Box(Modifier.offset(70.dp, 40.dp).sharedElement(still, this@AnimatedVisibility, along, renderInOverlayDuringTransition = overlay).requiredSize(20.dp).background(Color.Green))
                    }
                }
            }
            Box(Modifier.offset(50.dp, 80.dp).size(20.dp).background(Color.Blue))
        }
    }
    try {
        scene.render(0)
        shown[0].targetState = false
        shown[1].targetState = true
        // The element starts at the first frame after the one that finds the change.
        repeat(2) { scene.render(0) }
        return Bitmap.makeFromImage(scene.render(500_000_000L))
    } finally {
        scene.close()
    }
}

/** Half way the red element is at 40, 40 and 60 wide. */
fun sharedOverlays(): List<Map<String, Any?>> {
    val points = mapOf("alone" to (45 to 70), "overBlue" to (60 to 90), "overGreen" to (80 to 50), "outsideTheParent" to (95 to 70), "corner" to (42 to 42))
    val cases = listOf(Triple(true, 0f, null), Triple(true, 1f, null), Triple(false, 0f, null), Triple(true, 0f, RectangleShape), Triple(true, 0f, RoundedCornerShape(16.dp)), Triple(true, 0f, RoundedCornerShape(50)))
    return cases.map { (overlay, order, clip) ->
        val picture = half(overlay, order, clip)
        mapOf("overlay" to overlay, "zIndex" to order, "clip" to clip?.toString()) + points.mapValues { (_, point) -> picture.at(point.first, point.second) } +
            // How far from the left the red begins in the rows at the top.
            mapOf("begins" to listOf(40, 42, 44, 48, 52, 56, 62, 69).map { row -> (0 until 200).firstOrNull { picture.at(it, row) == "red" }?.minus(40) })
    }
}
