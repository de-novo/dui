// What a scroll position or a transformable value of Compose does once the application animates
// it to a place, every 16 ms on the clock of a scene, for Started.kt: a scrolling column, a lazy
// list of items 50 tall, a pager of pages 400 wide, and a transformable state whose changes add up.
import androidx.compose.foundation.ExperimentalFoundationApi
import androidx.compose.foundation.gestures.animateBy
import androidx.compose.foundation.gestures.animatePanBy
import androidx.compose.foundation.gestures.animateRotateBy
import androidx.compose.foundation.gestures.animateScrollBy
import androidx.compose.foundation.gestures.animateZoomBy
import androidx.compose.foundation.gestures.rememberScrollableState
import androidx.compose.foundation.gestures.rememberTransformableState
import androidx.compose.foundation.gestures.snapping.rememberSnapFlingBehavior
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.pager.HorizontalPager
import androidx.compose.foundation.pager.PagerDefaults
import androidx.compose.foundation.pager.PagerSnapDistance
import androidx.compose.foundation.pager.rememberPagerState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.unit.dp

/** A column 4000 tall in a scene 400 tall, scrolled by the call. */
private fun column(run: suspend (androidx.compose.foundation.ScrollState) -> Unit) = sampledCall { reader ->
    val state = rememberScrollState()
    Column(Modifier.fillMaxSize().verticalScroll(state)) { Box(Modifier.height(4000.dp)) }
    reader.read = { state.value.toFloat() }
    LaunchedEffect(Unit) { run(state) }
}

@OptIn(ExperimentalFoundationApi::class)
fun scrollCalls() = mapOf(
    "ScrollState.animateScrollTo" to column { state -> state.animateScrollTo(300) },
    "ScrollExtensionsKt.animateScrollBy" to sampledCall { reader ->
        var place by remember { mutableStateOf(0f) }
        val scrollable = rememberScrollableState { delta -> place += delta; delta }
        reader.read = { place }
        LaunchedEffect(Unit) { scrollable.animateScrollBy(300f) }
    },
    "LazyListState.animateScrollToItem" to sampledCall { reader ->
        val state = rememberLazyListState()
        LazyColumn(Modifier.fillMaxSize(), state = state) { items(100) { Box(Modifier.height(50.dp)) } }
        reader.read = { state.firstVisibleItemIndex * 50f + state.firstVisibleItemScrollOffset }
        LaunchedEffect(Unit) { state.animateScrollToItem(4) }
    },
    "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior" to snapped(0, 2000f),
    "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior.slow" to snapped(0, 300f),
    "LazyListSnapLayoutInfoProviderKt.rememberSnapFlingBehavior.back" to snapped(40, -3000f),
    "PagerDefaults.flingBehavior" to flung(0, 0f, 2000f),
    "PagerDefaults.flingBehavior.back" to flung(3, 0f, -2000f),
    "PagerDefaults.flingBehavior.slow" to flung(0, 0.3f, 300f),
    "PagerDefaults.flingBehavior.between" to flung(0, 0.3f, 2000f),
    "PagerDefaults.flingBehavior.betweenBack" to flung(3, -0.4f, -1500f),
    "PagerDefaults.flingBehavior.far" to flung(0, 0f, 8000f, 3),
    "PagerState.animateScrollToPage" to pager(1),
    "PagerState.animateScrollToPage.far" to pager(5),
    "TransformableStateKt.animatePanBy" to transformed({ _, pan, _ -> pan }) { animatePanBy(Offset(300f, 0f)) },
    "TransformableStateKt.animateZoomBy" to transformed({ zoom, _, _ -> zoom * 100f }) { animateZoomBy(3f) },
    "TransformableStateKt.animateRotateBy" to transformed({ _, _, turn -> turn }) { animateRotateBy(90f) },
    "TransformableStateKt.animateBy.zoom" to transformed({ zoom, _, _ -> zoom * 100f }) { animateBy(2f, Offset(300f, 0f), 45f) },
    "TransformableStateKt.animateBy.pan" to transformed({ _, pan, _ -> pan }) { animateBy(2f, Offset(300f, 0f), 45f) },
    "TransformableStateKt.animateBy.turn" to transformed({ _, _, turn -> turn }) { animateBy(2f, Offset(300f, 0f), 45f) },
)

/** A lazy list of items 50 tall, from item `first`, that a fling of `velocity` px/s snaps to the
 * middle of an item. */
private fun snapped(first: Int, velocity: Float) = sampledCall(100) { reader ->
    val state = rememberLazyListState(first)
    val fling = rememberSnapFlingBehavior(state)
    LazyColumn(Modifier.fillMaxSize(), state = state) { items(100) { Box(Modifier.height(50.dp)) } }
    reader.read = { state.firstVisibleItemIndex * 50f + state.firstVisibleItemScrollOffset }
    LaunchedEffect(Unit) { state.scroll { with(fling) { performFling(velocity) } } }
}

/** A pager of ten pages as wide as the scene, from `page` and `fraction` of the next, that a fling
 * of `velocity` px/s snaps to a page, passing at most `pages`. */
private fun flung(page: Int, fraction: Float, velocity: Float, pages: Int = 1) = sampledCall(100) { reader ->
    val state = rememberPagerState(page, fraction) { 10 }
    val fling = PagerDefaults.flingBehavior(state, PagerSnapDistance.atMost(pages))
    HorizontalPager(state, Modifier.fillMaxSize(), flingBehavior = fling) { Box(Modifier.fillMaxSize()) }
    reader.read = { (state.currentPage + state.currentPageOffsetFraction) * 400f }
    LaunchedEffect(Unit) { state.scroll { with(fling) { performFling(velocity) } } }
}

/** A pager of ten pages as wide as the scene, which the call scrolls to `page`. */
private fun pager(page: Int) = sampledCall { reader ->
    val state = rememberPagerState { 10 }
    HorizontalPager(state, Modifier.fillMaxSize()) { Box(Modifier.fillMaxSize()) }
    reader.read = { (state.currentPage + state.currentPageOffsetFraction) * 400f }
    LaunchedEffect(Unit) { state.animateScrollToPage(page) }
}

/** What the changes of a transformable state add up to: the zoom times 100, the pan along x or
 * the turn in degrees, as `read` picks. */
private fun transformed(read: (zoom: Float, pan: Float, turn: Float) -> Float, run: suspend androidx.compose.foundation.gestures.TransformableState.() -> Unit) = sampledCall { reader ->
    var zoom by remember { mutableStateOf(1f) }
    var pan by remember { mutableStateOf(0f) }
    var turn by remember { mutableStateOf(0f) }
    val state = rememberTransformableState { zoomChange, panChange, rotationChange ->
        zoom *= zoomChange
        pan += panChange.x
        turn += rotationChange
    }
    reader.read = { read(zoom, pan, turn) }
    LaunchedEffect(Unit) { state.run() }
}
