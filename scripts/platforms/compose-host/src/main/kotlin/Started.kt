// What a value of Compose does once the application starts, stops, seeks or snaps it, every 16 ms
// on the clock of a scene: `java … StartedKt FILE`. scripts/platforms/motion-started.mjs writes
// the result to fixtures/native-motion/compose-started.json.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.animation.core.Animatable
import androidx.compose.animation.core.AnimationState
import androidx.compose.animation.core.DeferredTargetAnimation
import androidx.compose.animation.core.DeferredTransitionState
import androidx.compose.animation.core.VectorConverter
import androidx.compose.animation.core.rememberDeferredTransition
import androidx.compose.animation.core.LinearEasing
import androidx.compose.animation.core.MutableTransitionState
import androidx.compose.animation.core.RepeatMode
import androidx.compose.animation.core.SeekableTransitionState
import androidx.compose.animation.core.animate
import androidx.compose.animation.core.animateFloat
import androidx.compose.animation.core.animateDecay
import androidx.compose.animation.core.animateTo
import androidx.compose.animation.core.createChildTransition
import androidx.compose.animation.core.infiniteRepeatable
import androidx.compose.animation.core.rememberInfiniteTransition
import androidx.compose.animation.core.rememberTransition
import androidx.compose.animation.core.tween
import androidx.compose.animation.core.updateTransition
import androidx.compose.animation.rememberSplineBasedDecay
import androidx.compose.foundation.gestures.AnchoredDraggableState
import androidx.compose.foundation.gestures.ScrollableDefaults
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.DraggableAnchors
import androidx.compose.foundation.gestures.animateTo
import androidx.compose.foundation.gestures.snapTo
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.material3.DrawerValue
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.ModalDrawerSheet
import androidx.compose.material3.ModalNavigationDrawer
import androidx.compose.material3.SearchBarValue
import androidx.compose.material3.pulltorefresh.rememberPullToRefreshState
import androidx.compose.material3.rememberDrawerState
import androidx.compose.material3.rememberSearchBarState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.withFrameNanos
import androidx.compose.runtime.setValue
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Density
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import java.io.File

private const val STEP_NANOS = 16_000_000L
private const val STEPS = 40
private const val FLING_STEPS = 120

/** `sampled` for the calls of other files. */
fun sampledCall(steps: Int = STEPS, content: @Composable (Reader) -> Unit) = sampled(steps, content)

/** The values that `read` gives at each frame of a scene with `content`, which `start` may change
 * after the first frame. */
private fun sampled(steps: Int = STEPS, content: @Composable (Reader) -> Unit): List<Double> {
    val reader = Reader()
    val time = FrameTime()
    val scene = ImageComposeScene(width = 400, height = 400, density = Density(1f), coroutineContext = time) { content(reader) }
    try {
        return (0..steps).map { step ->
            time.moveTo(step * STEP_NANOS)
            scene.render(step * STEP_NANOS)
            if (step == 0) reader.start()
            number(reader.read())
        }
    } finally {
        scene.close()
    }
}

class Reader {
    var read: () -> Float = { Float.NaN }
    var start: () -> Unit = {}
}

private val linear = tween<Float>(300, easing = LinearEasing)

private fun animatable(run: suspend Animatable<Float, *>.() -> Unit) = sampled { reader ->
    val value = remember { Animatable(0f) }
    reader.read = { value.value }
    LaunchedEffect(Unit) { value.run() }
}

private fun calls() = mapOf(
    "Animatable.animateTo" to animatable { animateTo(100f) },
    "Animatable.animateTo.tween" to animatable { animateTo(100f, linear) },
    "Animatable.animateTo.velocity" to animatable { animateTo(100f, initialVelocity = 2000f) },
    "Animatable.animateTo.back" to animatable { animateTo(100f, initialVelocity = -1500f) },
    "Animatable.snapTo" to animatable { snapTo(40f) },
    "Animatable.stop" to sampled { reader ->
        val value = remember { Animatable(0f) }
        reader.read = { value.value }
        LaunchedEffect(Unit) {
            launch { value.animateTo(100f, linear) }
            delay(160)
            value.stop()
        }
    },
    "AnimationScope.cancelAnimation" to sampled { reader ->
        val state = remember { AnimationState(0f) }
        reader.read = { state.value }
        LaunchedEffect(Unit) { state.animateTo(100f, linear) { if (value >= 50f) cancelAnimation() } }
    },
    "SuspendAnimationKt.animate" to sampled { reader ->
        var shown by remember { mutableStateOf(0f) }
        reader.read = { shown }
        LaunchedEffect(Unit) { animate(0f, 100f) { value, _ -> shown = value } }
    },
    "SuspendAnimationKt.animate.tween" to sampled { reader ->
        var shown by remember { mutableStateOf(0f) }
        reader.read = { shown }
        LaunchedEffect(Unit) { animate(0f, 100f, animationSpec = linear) { value, _ -> shown = value } }
    },
    "SuspendAnimationKt.animateTo" to sampled { reader ->
        val state = remember { AnimationState(0f) }
        reader.read = { state.value }
        LaunchedEffect(Unit) { state.animateTo(100f) }
    },
) + transitions() + states() + flings()

private fun transitions() = mapOf(
    "TransitionKt.updateTransition" to sampled { reader ->
        var on by remember { mutableStateOf(false) }
        val value by updateTransition(on).animateFloat { if (it) 100f else 0f }
        reader.read = { value }
        reader.start = { on = true }
    },
    "TransitionKt.rememberTransition" to sampled { reader ->
        val state = remember { MutableTransitionState(false) }
        val value by rememberTransition(state).animateFloat({ linear }) { if (it) 100f else 0f }
        reader.read = { value }
        reader.start = { state.targetState = true }
    },
    "TransitionKt.createChildTransition" to sampled { reader ->
        var on by remember { mutableStateOf(false) }
        val child = updateTransition(on).createChildTransition { if (it) 2 else 0 }
        val value by child.animateFloat({ linear }) { it * 50f }
        reader.read = { value }
        reader.start = { on = true }
    },
    "InfiniteTransitionKt.rememberInfiniteTransition" to sampled { reader ->
        val value by rememberInfiniteTransition().animateFloat(0f, 100f, infiniteRepeatable(tween(200, easing = LinearEasing), RepeatMode.Reverse))
        reader.read = { value }
    },
    "SeekableTransitionState.seekTo" to seekable { seekTo(0.4f, true) },
    "SeekableTransitionState.animateTo" to seekable { seekTo(0.4f, true); animateTo(true, linear) },
    "SeekableTransitionState.animateTo.default" to seekable { seekTo(0.4f, true); animateTo(true) },
    "SeekableTransitionState.snapTo" to seekable { snapTo(true) },
    "DeferredTransitionState.animateTo" to sampled { reader ->
        val state = remember { DeferredTransitionState(false) }
        val value by rememberDeferredTransition(state).animateFloat({ linear }) { if (it) 100f else 0f }
        reader.read = { value }
        reader.start = { state.defer(true) }
        LaunchedEffect(Unit) {
            delay(96)
            state.animateTo(true)
        }
    },
    "DeferredTargetAnimation.updateTarget" to sampled { reader ->
        val animation = remember { DeferredTargetAnimation(Float.VectorConverter) }
        val scope = rememberCoroutineScope()
        var shown by remember { mutableStateOf(0f) }
        reader.read = { shown }
        reader.start = { animation.updateTarget(0f, scope, linear) }
        LaunchedEffect(Unit) {
            delay(32)
            shown = animation.updateTarget(100f, scope, linear)
            while (true) {
                withFrameNanos {}
                shown = animation.updateTarget(100f, scope, linear)
            }
        }
    },
)

private fun seekable(run: suspend SeekableTransitionState<Boolean>.() -> Unit) = sampled { reader ->
    val state = remember { SeekableTransitionState(false) }
    val value by rememberTransition(state).animateFloat({ linear }) { if (it) 100f else 0f }
    reader.read = { value }
    LaunchedEffect(Unit) { state.run() }
}

private fun anchored(run: suspend AnchoredDraggableState<Int>.() -> Unit) = sampled { reader ->
    val state = remember { AnchoredDraggableState(0, DraggableAnchors { 0 at 0f; 1 at 100f }) }
    reader.read = { state.offset }
    LaunchedEffect(Unit) { state.run() }
}

private fun states() = mapOf(
    "AnchoredDraggableKt.animateTo" to anchored { animateTo(1) },
    "AnchoredDraggableKt.animateTo.tween" to anchored { animateTo(1, linear) },
    "AnchoredDraggableKt.snapTo" to anchored { snapTo(1) },
    "DrawerState.animateTo" to drawer(snaps = false),
    "DrawerState.snapTo" to drawer(snaps = true),
    "SearchBarState.animateToExpanded" to sampled { reader ->
        val state = rememberSearchBarState()
        reader.read = { state.progress * 100f }
        LaunchedEffect(Unit) { state.animateToExpanded() }
    },
    "SearchBarState.animateToCollapsed" to sampled { reader ->
        val state = rememberSearchBarState(initialValue = SearchBarValue.Expanded)
        reader.read = { state.progress * 100f }
        LaunchedEffect(Unit) { state.animateToCollapsed() }
    },
    "SearchBarState.snapTo" to sampled { reader ->
        val state = rememberSearchBarState()
        reader.read = { state.progress * 100f }
        LaunchedEffect(Unit) { state.snapTo(0.4f) }
    },
    "PullToRefreshState.animateToThreshold" to sampled { reader ->
        val state = rememberPullToRefreshState()
        reader.read = { state.distanceFraction * 100f }
        LaunchedEffect(Unit) { state.animateToThreshold() }
    },
    "PullToRefreshState.animateToHidden" to sampled { reader ->
        val state = rememberPullToRefreshState()
        reader.read = { state.distanceFraction * 100f }
        LaunchedEffect(Unit) { state.snapTo(1f); state.animateToHidden() }
    },
    "PullToRefreshState.snapTo" to sampled { reader ->
        val state = rememberPullToRefreshState()
        reader.read = { state.distanceFraction * 100f }
        LaunchedEffect(Unit) { state.snapTo(0.5f) }
    },
)

/** A fling of 2000 px a second on a list without ends, by the default behavior of a scrollable and
 * by a decay spec of Material's scroll behaviors. */
private fun flings() = mapOf(
    "ScrollableDefaults.flingBehavior" to sampled(FLING_STEPS) { reader ->
        var place by remember { mutableStateOf(0f) }
        val scrollable = rememberScrollableState { delta -> place += delta; delta }
        val behavior = ScrollableDefaults.flingBehavior()
        reader.read = { place }
        LaunchedEffect(Unit) { scrollable.scroll { with(behavior) { performFling(2000f) } } }
    },
    "TopAppBarDefaults.flingAnimationSpec" to sampled(FLING_STEPS) { reader ->
        val decay = rememberSplineBasedDecay<Float>()
        val value = remember { Animatable(0f) }
        reader.read = { value.value }
        LaunchedEffect(Unit) { value.animateDecay(-1500f, decay) }
    },
)

/** How far a drawer 300 wide has come out, as a share of its width times 100. */
private fun drawer(snaps: Boolean) = sampled { reader ->
    val state = rememberDrawerState(DrawerValue.Closed)
    ModalNavigationDrawer(drawerContent = { ModalDrawerSheet(Modifier.fillMaxSize()) {} }, drawerState = state) { Box(Modifier.fillMaxSize()) }
    reader.read = { state.currentOffset }
    LaunchedEffect(Unit) {
        delay(16)
        if (snaps) state.snapTo(DrawerValue.Open) else state.animateTo(DrawerValue.Open, linear)
    }
}

fun main(args: Array<String>) {
    File(args[0]).writeText(json(mapOf("stepMs" to 16, "calls" to calls() + scrollCalls() + anchoredCalls() + momentumCalls() + carouselCalls())))
}
