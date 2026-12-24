// What a box that drags between anchors does once the finger lets go, every 16 ms on the clock of
// a scene, for Started.kt: anchors at 0, 200 and 400, from a place the drag left it at, with the
// fling of AnchoredDraggableDefaults or animateToWithDecay.
import androidx.compose.foundation.gestures.AnchoredDraggableDefaults
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.animateToWithDecay
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember

private fun anchors() = AnchoredDraggableState(0, DraggableAnchors { 0 at 0f; 1 at 200f; 2 at 400f })

/** A fling of `velocity` px/s by the fling behavior of AnchoredDraggableDefaults, from `from`. */
private fun flungAnchored(from: Float, velocity: Float) = sampledCall(60) { reader ->
    val state = remember { anchors() }
    val fling = AnchoredDraggableDefaults.flingBehavior(state)
    reader.read = { state.offset }
    LaunchedEffect(Unit) {
        state.anchoredDrag {
            dragTo(from)
            val scope = object : ScrollScope {
                override fun scrollBy(pixels: Float): Float {
                    val before = state.offset
                    dragTo(before + pixels)
                    return state.offset - before
                }
            }
            with(fling) { scope.performFling(velocity) }
        }
    }
}

/** animateToWithDecay to the anchor at 200 with `velocity` px/s, from `from`. */
private fun decayed(from: Float, velocity: Float) = sampledCall(60) { reader ->
    val state = remember { anchors() }
    reader.read = { state.offset }
    LaunchedEffect(Unit) {
        state.anchoredDrag { dragTo(from) }
        state.animateToWithDecay(1, velocity)
    }
}

fun anchoredCalls() = mapOf(
    "AnchoredDraggableDefaults.flingBehavior" to flungAnchored(130f, 1000f),
    "AnchoredDraggableDefaults.flingBehavior.slow" to flungAnchored(80f, 50f),
    "AnchoredDraggableDefaults.flingBehavior.slowPast" to flungAnchored(130f, 50f),
    "AnchoredDraggableKt.animateToWithDecay" to decayed(0f, 2000f),
    "AnchoredDraggableKt.animateToWithDecay.short" to decayed(0f, 300f),
    "AnchoredDraggableKt.animateToWithDecay.back" to decayed(0f, -500f),
)
