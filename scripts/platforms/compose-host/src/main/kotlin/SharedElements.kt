// Where the content of a shared element is drawn on its way, and what the box beside it sees.
@file:OptIn(ExperimentalSharedTransitionApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope.PlaceholderSize
import androidx.compose.animation.SharedTransitionScope.ResizeMode
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers

private const val DURATION = 1000
private const val STEPS = 4

private val small = Rect(10f, 20f, 50f, 50f)
private val large = Rect(60f, 80f, 160f, 200f)
private val contentScales = mapOf(
    "FillWidth" to ContentScale.FillWidth, "FillHeight" to ContentScale.FillHeight, "FillBounds" to ContentScale.FillBounds,
    "Fit" to ContentScale.Fit, "Crop" to ContentScale.Crop, "Inside" to ContentScale.Inside, "None" to ContentScale.None,
)
private val contentAlignments = mapOf("Center" to Alignment.Center, "TopStart" to Alignment.TopStart, "BottomEnd" to Alignment.BottomEnd)
private val placeholders = mapOf("ContentSize" to PlaceholderSize.ContentSize, "AnimatedSize" to PlaceholderSize.AnimatedSize)

private class SharedWay(val from: Rect, val to: Rect, val mode: ResizeMode?, val place: PlaceholderSize?)

private fun numbers(vararg values: Float) = values.map { number(it) }

/** The content and the box below it at every quarter of the way. A `mode` of null is a
 * `sharedElement`, whose content is laid out in the box. */
private fun way(way: SharedWay): List<Map<String, Any?>> {
    val shown = listOf(MutableTransitionState(true), MutableTransitionState(false))
    var content: LayoutCoordinates? = null
    var below: LayoutCoordinates? = null
    val scene = ImageComposeScene(width = 300, height = 300, coroutineContext = Dispatchers.Unconfined) {
        SharedTransitionLayout(Modifier.fillMaxSize()) {
            listOf(way.from, way.to).forEachIndexed { index, box ->
                AnimatedVisibility(shown[index], enter = EnterTransition.None, exit = ExitTransition.None) {
                    Column(Modifier.offset(box.left.dp, box.top.dp)) {
                        val key = rememberSharedContentState("box")
                        val along = androidx.compose.animation.BoundsTransform { _, _ -> tween(DURATION, easing = LinearEasing) }
                        val place = way.place ?: PlaceholderSize.ContentSize
                        val shared = if (way.mode == null) {
                            Modifier.sharedElement(key, this@AnimatedVisibility, along, place)
                        } else {
                            Modifier.sharedBounds(key, this@AnimatedVisibility, EnterTransition.None, ExitTransition.None, along, way.mode, place)
                        }
                        Box(shared.size(box.width.dp, box.height.dp).background(Color.Red).onPlaced { if (index == 1) content = it })
                        Box(Modifier.size(5.dp).onPlaced { if (index == 1) below = it })
                    }
                }
            }
        }
    }
    try {
        scene.render(0)
        shown[0].targetState = false
        shown[1].targetState = true
        scene.render(0)
        return (0..STEPS).map { step ->
            scene.render(step * DURATION * 1_000_000L / STEPS)
            val drawn = content!!
            val start = drawn.localToRoot(Offset.Zero)
            val end = drawn.localToRoot(Offset(drawn.size.width.toFloat(), drawn.size.height.toFloat()))
            mapOf("content" to numbers(start.x, start.y, end.x - start.x, end.y - start.y), "laidOut" to listOf(drawn.size.width, drawn.size.height), "below" to numbers(below!!.localToRoot(Offset.Zero).y))
        }
    } finally {
        scene.close()
    }
}

private fun box(rect: Rect) = numbers(rect.left, rect.top, rect.width, rect.height)

fun sharedElements(): List<Map<String, Any?>> = listOf(small to large, large to small).flatMap { (from, to) ->
    val ends = mapOf("from" to box(from), "to" to box(to))
    val laidOut = placeholders.flatMap { (name, place) ->
        listOf(null, ResizeMode.RemeasureToBounds).map { mode ->
            ends + mapOf("type" to if (mode == null) "sharedElement" else "sharedBounds", "resizeMode" to mode?.let { "RemeasureToBounds" }, "placeholderSize" to name, "samples" to way(SharedWay(from, to, mode, place)))
        }
    }
    val scaled = contentScales.flatMap { (scaleName, scale) ->
        contentAlignments.map { (alignmentName, alignment) ->
            val place = if (alignmentName == "TopStart") "AnimatedSize" else "ContentSize"
            ends + mapOf("type" to "sharedBounds", "contentScale" to scaleName, "alignment" to alignmentName, "placeholderSize" to place, "samples" to way(SharedWay(from, to, ResizeMode.scaleToBounds(scale, alignment), placeholders.getValue(place))))
        }
    }
    laidOut + scaled
}
