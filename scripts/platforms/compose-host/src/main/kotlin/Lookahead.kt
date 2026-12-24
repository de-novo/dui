// Content that already has its final place or size while the boxes around it still change.
@file:OptIn(ExperimentalSharedTransitionApi::class, ExperimentalComposeUiApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.SharedTransitionScope.ResizeMode
import androidx.compose.animation.animateBounds
import androidx.compose.animation.animateContentSize
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.LookaheadScope
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.DpSize
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers

private const val WAY_MS = 1000
private const val QUARTERS = 4
private val evenly = BoundsTransform { _, _ -> tween(WAY_MS, easing = LinearEasing) }

/** Where a box is drawn, from the top left of the scene. */
private fun drawn(box: LayoutCoordinates): List<Any?> {
    val start = box.localToRoot(Offset.Zero)
    val end = box.localToRoot(Offset(box.size.width.toFloat(), box.size.height.toFloat()))
    return listOf(start.x, start.y, end.x - start.x, end.y - start.y).map { number(it) }
}

private fun <T> scene(change: () -> Unit, frame: () -> T, content: @Composable () -> Unit): List<T> {
    val scene = ImageComposeScene(width = 300, height = 300, coroutineContext = Dispatchers.Unconfined, content = content)
    try {
        scene.render(0)
        change()
        // The change is found in the first frame, and the way begins in the next one.
        repeat(2) { scene.render(0) }
        return (0..QUARTERS).map { quarter ->
            scene.render(quarter * WAY_MS * 1_000_000L / QUARTERS)
            frame()
        }
    } finally {
        scene.close()
    }
}

private class Kept(val name: String, val modifier: SharedTransitionScope.() -> Modifier)

private val keptWays = listOf(
    Kept("nothing") { Modifier },
    Kept("size") { Modifier.skipToLookaheadSize() },
    Kept("position") { Modifier.skipToLookaheadPosition() },
    Kept("both") { Modifier.skipToLookaheadPosition().skipToLookaheadSize() },
)
private class ContentPlace(val name: String, val across: Alignment.Horizontal, val down: Alignment.Vertical) {
    val arrangement = Arrangement.spacedBy(0.dp, down)
}

private val contentPlaces = listOf(
    ContentPlace("start", Alignment.Start, Alignment.Top),
    ContentPlace("center", Alignment.CenterHorizontally, Alignment.CenterVertically),
    ContentPlace("end", Alignment.End, Alignment.Bottom),
)
private val narrowBox = DpSize(40.dp, 30.dp)
private val wideBox = DpSize(120.dp, 100.dp)

/** A shared box goes from one place and size to another, and lays its content out in the size
 * of the moment. In it are a box of 60 by 50 and, below, one of the height `last`. A box
 * of the height `first` comes before them, with 4 between each two. */
private fun inSharedBounds(kept: Kept, place: ContentPlace, grows: Boolean, first: Int = 0, last: Int = 0): List<Map<String, Any?>> {
    val shown = listOf(MutableTransitionState(true), MutableTransitionState(false))
    var parent: LayoutCoordinates? = null
    var content: LayoutCoordinates? = null
    var below: LayoutCoordinates? = null
    val sizes = if (grows) listOf(narrowBox, wideBox) else listOf(wideBox, narrowBox)
    val change = {
        shown[0].targetState = false
        shown[1].targetState = true
    }
    val frame = { mapOf("parent" to drawn(parent!!), "content" to drawn(content!!), "below" to drawn(below!!)) }
    return scene(change, frame) {
        SharedTransitionLayout(Modifier.fillMaxSize()) {
            listOf(20, 100).forEachIndexed { index, start ->
                AnimatedVisibility(shown[index], enter = EnterTransition.None, exit = ExitTransition.None) {
                    val shared = Modifier.sharedBounds(rememberSharedContentState("box"), this@AnimatedVisibility, EnterTransition.None, ExitTransition.None, evenly, ResizeMode.RemeasureToBounds)
                    val box = Modifier.offset(start.dp, (start / 2).dp).then(shared).size(sizes[index]).onPlaced { if (index == 1) parent = it }
                    Column(box, verticalArrangement = if (first > 0) Arrangement.spacedBy(4.dp, place.down) else place.arrangement, horizontalAlignment = place.across) {
                        if (first > 0) Box(Modifier.size(10.dp, first.dp))
                        Box(kept.modifier(this@SharedTransitionLayout).onPlaced { if (index == 1) content = it }.size(60.dp, 50.dp))
                        Box(Modifier.onPlaced { if (index == 1) below = it }.size(last.dp))
                    }
                }
            }
        }
    }
}

/** A box that animates its own size, in one that moves. Its content has the final size, cut at
 * the size of the moment. */
private fun sizeInMovingBox(): List<Map<String, Any?>> {
    var changed by mutableStateOf(false)
    var content: LayoutCoordinates? = null
    return scene({ changed = true }, { mapOf("content" to drawn(content!!)) }) {
        LookaheadScope {
            Box(Modifier.offset(if (changed) 100.dp else 20.dp, 10.dp).animateBounds(this, boundsTransform = evenly).size(150.dp)) {
                Box(Modifier.animateContentSize(tween(WAY_MS, easing = LinearEasing)).onPlaced { content = it }.size(if (changed) 80.dp else 40.dp))
            }
        }
    }
}

/** A box goes 40 to the right in a parent that goes 100 to the right at once: by an offset, or
 * as a frame of reference, as a scroller moves its content. */
private fun inMovedParent(isFrame: Boolean, animatesFrame: Boolean): List<Map<String, Any?>> {
    var changed by mutableStateOf(false)
    var content: LayoutCoordinates? = null
    return scene({ changed = true }, { mapOf("content" to drawn(content!!)) }) {
        LookaheadScope {
            val x = if (changed) 110 else 10
            val moved = Modifier.layout { measurable, constraints ->
                val placeable = measurable.measure(constraints)
                layout(placeable.width, placeable.height) {
                    if (isFrame) withMotionFrameOfReferencePlacement { placeable.place(x, 0) } else placeable.place(x, 0)
                }
            }
            Row(moved.size(150.dp)) {
                Spacer(Modifier.width(if (changed) 40.dp else 0.dp))
                Box(Modifier.animateBounds(this@LookaheadScope, boundsTransform = evenly, animateMotionFrameOfReference = animatesFrame).onPlaced { content = it }.size(20.dp))
            }
        }
    }
}

/** A box that moves in a scope without an animation. */
private fun inScopeAlone(): List<Map<String, Any?>> {
    var changed by mutableStateOf(false)
    var content: LayoutCoordinates? = null
    return scene({ changed = true }, { mapOf("content" to drawn(content!!)) }) {
        LookaheadScope { Box(Modifier.offset(if (changed) 60.dp else 0.dp, 0.dp).onPlaced { content = it }.size(if (changed) 40.dp else 20.dp)) }
    }
}

fun lookahead(): Map<String, Any?> = mapOf(
    "kept" to listOf(true, false).flatMap { grows ->
        keptWays.flatMap { kept ->
            contentPlaces.map { place -> mapOf("keeps" to kept.name, "place" to place.name, "grows" to grows, "samples" to inSharedBounds(kept, place, grows)) }
        }
    },
    // The boxes before a kept one take their part of the room first.
    "keptAfterAnother" to contentPlaces.map { place ->
        mapOf("place" to place.name, "first" to 12, "between" to 4, "samples" to inSharedBounds(keptWays.first { it.name == "size" }, place, true, 12))
    },
    "keptBeforeAnother" to contentPlaces.map { place ->
        mapOf("place" to place.name, "first" to 12, "last" to 30, "between" to 4, "samples" to inSharedBounds(keptWays.first { it.name == "size" }, place, true, 12, 30))
    },
    "sizeInMovingBox" to sizeInMovingBox(),
    "inMovedParent" to listOf(false to false, true to false, true to true).map { (isFrame, animates) -> mapOf("isFrame" to isFrame, "animateMotionFrameOfReference" to animates, "samples" to inMovedParent(isFrame, animates)) },
    "inScopeAlone" to inScopeAlone(),
)
