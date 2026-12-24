// Where a carousel of material3 goes once the application flings it, every 16 ms on the clock of a
// scene, for Started.kt: a carousel of ten items in a scene 400 wide, flung from its first item
// with the fling behaviors of CarouselDefaults. The place is the sum of what the fling scrolled.
// `CarouselLayout` gives the layout of its pager: the page size, the spacing, the page count and,
// for each page, the snap position that its keylines give, which the adapter gives for a carousel.
@file:OptIn(ExperimentalMaterial3Api::class)

import androidx.compose.foundation.gestures.ScrollScope
import androidx.compose.foundation.gestures.TargetedFlingBehavior
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.pager.PagerState
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.carousel.CarouselDefaults
import androidx.compose.material3.carousel.CarouselState
import androidx.compose.material3.carousel.HorizontalMultiBrowseCarousel
import androidx.compose.material3.carousel.HorizontalUncontainedCarousel
import androidx.compose.material3.carousel.rememberCarouselState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.dp

private const val ITEMS = 10
private const val CAROUSEL_STEPS = 120

/** The pager behind the carousel, which material3 keeps internal: its getter has the name that
 * Kotlin gives an internal member of the Compose Multiplatform module. */
private fun pagerOf(state: CarouselState): PagerState =
    CarouselState::class.java.getMethod("getPagerState\$org_jetbrains_compose_material3_material3").invoke(state) as PagerState

/** A multi-browse carousel of items that prefer to be 186 wide, or an uncontained one of items 180 wide. */
@Composable
private fun carousel(state: CarouselState, fling: TargetedFlingBehavior, multiBrowse: Boolean) {
    val modifier = Modifier.fillMaxSize()
    val item: @Composable (Int) -> Unit = { Box(Modifier.fillMaxSize().height(200.dp)) }
    if (multiBrowse) {
        HorizontalMultiBrowseCarousel(state, preferredItemWidth = 186.dp, modifier = modifier, flingBehavior = fling) { item(it) }
    } else {
        HorizontalUncontainedCarousel(state, itemWidth = 180.dp, modifier = modifier, flingBehavior = fling) { item(it) }
    }
}

/** The places of a carousel that a fling of `velocity` px/s moves. */
private fun flung(velocity: Float, multiBrowse: Boolean, behavior: @Composable (CarouselState) -> TargetedFlingBehavior) =
    sampledCall(CAROUSEL_STEPS) { reader ->
        val state = rememberCarouselState { ITEMS }
        val fling = behavior(state)
        carousel(state, fling, multiBrowse)
        val place = remember { floatArrayOf(0f) }
        reader.read = { place[0] }
        LaunchedEffect(Unit) {
            state.scroll {
                val scope = this
                val counting = object : ScrollScope {
                    override fun scrollBy(pixels: Float): Float = scope.scrollBy(pixels).also { place[0] += it }
                }
                with(fling) { counting.performFling(velocity) }
            }
        }
    }

/** The layout of the pager of a carousel, one number a step: its page size, spacing and page
 * count, then the snap position of each page. */
private fun layout(multiBrowse: Boolean) = sampledCall(ITEMS + 2) { reader ->
    val state = rememberCarouselState { ITEMS }
    carousel(state, CarouselDefaults.noSnapFlingBehavior(), multiBrowse)
    val numbers = remember { mutableListOf<Float>() }
    reader.read = {
        if (numbers.isEmpty()) {
            val info = pagerOf(state).layoutInfo
            numbers += listOf(info.pageSize.toFloat(), info.pageSpacing.toFloat(), ITEMS.toFloat())
            for (index in 0 until ITEMS) {
                numbers += with(info.snapPosition) {
                    position(info.viewportSize.width, info.pageSize, info.beforeContentPadding, info.afterContentPadding, index, ITEMS)
                }.toFloat()
            }
        }
        numbers.removeAt(0)
    }
}

fun carouselCalls(): Map<String, List<Double>> {
    return mapOf(
        "CarouselLayout.multiBrowse" to layout(true),
        "CarouselLayout.uncontained" to layout(false),
        "CarouselDefaults.singleAdvanceFlingBehavior" to flung(2000f, true) { CarouselDefaults.singleAdvanceFlingBehavior(it) },
        "CarouselDefaults.singleAdvanceFlingBehavior.slow" to flung(300f, true) { CarouselDefaults.singleAdvanceFlingBehavior(it) },
        "CarouselDefaults.multiBrowseFlingBehavior" to flung(3000f, true) { CarouselDefaults.multiBrowseFlingBehavior(it) },
        "CarouselDefaults.noSnapFlingBehavior" to flung(2000f, false) { CarouselDefaults.noSnapFlingBehavior() },
    )
}
