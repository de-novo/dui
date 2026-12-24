// Where a shared element of Compose is drawn on its way when the application hands it the speed of
// a gesture with prepareTransitionWithInitialVelocity before the screens change, every 16 ms on the
// clock of a scene, for Started.kt. The element is 40 wide, at x 10 on the screen that goes and at
// x 200 on the one that comes; the read is the x of the content that comes, or of the one that goes
// before the other has a place, and -1 before either has one. Each case runs once with the speed
// and once without it.
@file:OptIn(ExperimentalSharedTransitionApi::class)

import androidx.compose.animation.AnimatedVisibility
import androidx.compose.animation.BoundsTransform
import androidx.compose.animation.EnterTransition
import androidx.compose.animation.ExitTransition
import androidx.compose.animation.ExperimentalSharedTransitionApi
import androidx.compose.animation.SharedTransitionLayout
import androidx.compose.animation.SharedTransitionScope
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.spring
import androidx.compose.animation.core.tween
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onPlaced
import androidx.compose.ui.unit.Velocity
import androidx.compose.ui.unit.dp

private const val MOMENTUM_STEPS = 90
private val PLACES = listOf(10, 200)

/** The element moving between the two screens by `transform`, the default one when it is null,
 * after the application has handed it `speed` px/s along x. */
private fun handed(speed: Float, transform: BoundsTransform?) = sampledCall(MOMENTUM_STEPS) { reader ->
    val shown = remember { listOf(MutableTransitionState(true), MutableTransitionState(false)) }
    val placed = remember { arrayOfNulls<LayoutCoordinates>(2) }
    val states = remember { arrayOfNulls<SharedTransitionScope.SharedContentState>(2) }
    SharedTransitionLayout(Modifier.fillMaxSize()) {
        PLACES.forEachIndexed { index, x ->
            AnimatedVisibility(shown[index], enter = EnterTransition.None, exit = ExitTransition.None) {
                val state = rememberSharedContentState("box").also { states[index] = it }
                val shared = if (transform == null) Modifier.sharedElement(state, this@AnimatedVisibility)
                else Modifier.sharedElement(state, this@AnimatedVisibility, transform)
                Box(Modifier.offset(x.dp, 20.dp).then(shared).size(40.dp).onPlaced { placed[index] = it })
            }
        }
    }
    reader.read = {
        val drawn = placed[1]?.takeIf { it.isAttached } ?: placed[0]
        drawn?.localToRoot(Offset.Zero)?.x ?: -1f
    }
    reader.start = {
        if (speed != 0f) states[0]?.prepareTransitionWithInitialVelocity(Velocity(speed, 0f))
        shown[0].targetState = false
        shown[1].targetState = true
    }
}

private val linearWay = BoundsTransform { _, _ -> tween(600, easing = LinearEasing) }
private val bouncyWay = BoundsTransform { _, _ -> spring(dampingRatio = 0.6f, stiffness = 300f) }

fun momentumCalls() = listOf(0f, 2000f).flatMap { speed ->
    val name = if (speed == 0f) "still" else "handed"
    listOf(
        "SharedContentState.prepareTransitionWithInitialVelocity.default.$name" to handed(speed, null),
        "SharedContentState.prepareTransitionWithInitialVelocity.tween.$name" to handed(speed, linearWay),
        "SharedContentState.prepareTransitionWithInitialVelocity.spring.$name" to handed(speed, bouncyWay),
    )
}.toMap()
