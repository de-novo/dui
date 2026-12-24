// The cases of the bars at the top and the bottom of a page: with one row and with two, before
// and after the page scrolls under them.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.width
import androidx.compose.material3.BottomAppBar
import androidx.compose.material3.BottomAppBarDefaults
import androidx.compose.material3.CenterAlignedTopAppBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.FlexibleBottomAppBar
import androidx.compose.material3.LargeFlexibleTopAppBar
import androidx.compose.material3.LargeTopAppBar
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.MediumFlexibleTopAppBar
import androidx.compose.material3.MediumTopAppBar
import androidx.compose.material3.Text
import androidx.compose.material3.TopAppBar
import androidx.compose.material3.TopAppBarDefaults
import androidx.compose.material3.TopAppBarScrollBehavior
import androidx.compose.material3.TwoRowsTopAppBar
import androidx.compose.material3.Typography
import androidx.compose.material3.contentColorFor
import androidx.compose.material3.rememberTopAppBarState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

private const val PAGE = 360
private const val ICON = 24
private const val FAB = 56

/** How far the page has scrolled under the bar, in pixels: farther than any bar is high. */
private const val SCROLLED = 400f

private val none = WindowInsets(0, 0, 0, 0)

/** What a bar shows beside its title. */
private class Shown(val leading: Boolean = true, val subtitle: Boolean = false, val actions: Int = 1)

private typealias Slot = @Composable () -> Unit

/** The composable of a bar, given its title, subtitle, icon, actions and scroll behavior. */
private typealias TopBar = @Composable (title: Slot, subtitle: Slot, icon: Slot, actions: @Composable RowScope.() -> Unit, scroll: TopAppBarScrollBehavior?) -> Unit

@Composable
private fun barStyle(): Map<String, Any> = TopAppBarDefaults.topAppBarColors().run {
    colors("container" to containerColor, "scrolled" to scrolledContainerColor, "navigation" to navigationIconContentColor, "title" to titleContentColor, "subtitle" to subtitleContentColor, "actions" to actionIconContentColor)
}

/** A text that a bar has twice, one of them transparent: only the one in the style of the row on
 * show is recorded. */
private fun once(text: String, style: @Composable () -> TextStyle): Slot = {
    if (LocalTextStyle.current.fontSize == style().fontSize) Label(text) else Text(text)
}

private fun top(
    variant: String?,
    source: String,
    form: String? = null,
    shown: Shown = Shown(),
    title: @Composable () -> TextStyle,
    subtitle: @Composable () -> TextStyle = { MaterialTheme.typography.labelMedium },
    scroll: (@Composable () -> TopAppBarScrollBehavior)? = null,
    make: TopBar,
) = Spec(
    kind = "navigation-bar",
    variant = variant,
    form = form,
    source = source,
    states = listOf(emptyList()),
    numbers = if (scroll == null) emptyMap() else mapOf("scrolled" to 1),
    width = PAGE,
    content = { listOfNotNull(block(ICON).at("leading").takeIf { shown.leading }, words("Title").at("title"), words("Subtitle").at("subtitle").takeIf { shown.subtitle }) + List(shown.actions) { block(ICON).at("actions") } },
    style = { barStyle() },
    build = { _, _ ->
        Box(Modifier.width(PAGE.dp)) {
            make(once("Title", title), once("Subtitle", subtitle), { if (shown.leading) Block(ICON, "leading") }, { repeat(shown.actions) { Block(ICON, if (it == 0) "actions" else "actions$it") } }, scroll?.invoke())
        }
    },
)

/** A bar that stays while the page has scrolled under it. */
private val pinned: @Composable () -> TopAppBarScrollBehavior = {
    TopAppBarDefaults.pinnedScrollBehavior(rememberTopAppBarState(-SCROLLED, 0f, -SCROLLED))
}

/** A bar of this height that has left only its first row. */
private fun collapsed(expanded: Dp): @Composable () -> TopAppBarScrollBehavior = {
    val second = with(LocalDensity.current) { (expanded - TopAppBarDefaults.TopAppBarExpandedHeight).toPx() }
    TopAppBarDefaults.exitUntilCollapsedScrollBehavior(rememberTopAppBarState(-second, -second, -SCROLLED))
}

private val small: @Composable () -> TextStyle = { MaterialTheme.typography.titleLarge }

private val oneRow = run {
    val plain: TopBar = { title, _, icon, actions, scroll -> TopAppBar(title, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll) }
    val both: TopBar = { title, subtitle, icon, actions, scroll -> TopAppBar(title, subtitle, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll) }
    val centered: TopBar = { title, _, icon, actions, scroll -> CenterAlignedTopAppBar(title, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll) }
    listOf(
        top(null, "TopAppBar", title = small, make = plain),
        top(null, "TopAppBar", "bare", Shown(leading = false, actions = 0), small, make = plain),
        top(null, "TopAppBar", "subtitle", Shown(subtitle = true), small, make = both),
        top(null, "TopAppBar", "scrolled", title = small, scroll = pinned, make = plain),
        top("centered", "CenterAlignedTopAppBar", title = small, make = centered),
        top("centered", "CenterAlignedTopAppBar", "actions", Shown(leading = false, actions = 2), small, make = centered),
    )
}

/** A bar with two rows as the page starts, and as the page has scrolled under it: then it is the
 * bar with one row. */
private fun twoRows(variant: String, source: String, shown: Shown, expanded: Dp, title: @Composable () -> TextStyle, subtitle: @Composable () -> TextStyle, make: TopBar): List<Spec> {
    val form = "subtitle".takeIf { shown.subtitle }
    return listOf(
        top(variant, source, form, shown, title, subtitle, make = make),
        top(null, source, listOfNotNull(variant, form, "collapsed").joinToString("-"), shown, small, scroll = collapsed(expanded), make = make),
    )
}

private val taller = run {
    val type: @Composable () -> Typography = { MaterialTheme.typography }
    val plain = Shown()
    val more = Shown(subtitle = true)
    twoRows("medium", "MediumTopAppBar", plain, TopAppBarDefaults.MediumAppBarExpandedHeight, { type().headlineSmall }, { type().labelMedium }) { title, _, icon, actions, scroll -> MediumTopAppBar(title, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll) } +
        twoRows("large", "LargeTopAppBar", plain, TopAppBarDefaults.LargeAppBarExpandedHeight, { type().headlineMedium }, { type().labelMedium }) { title, _, icon, actions, scroll -> LargeTopAppBar(title, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll) } +
        listOf(plain, more).flatMap { shown ->
            twoRows("medium-flexible", "MediumFlexibleTopAppBar", shown, if (shown.subtitle) TopAppBarDefaults.MediumFlexibleAppBarWithSubtitleExpandedHeight else TopAppBarDefaults.MediumFlexibleAppBarWithoutSubtitleExpandedHeight, { type().headlineMedium }, { type().labelLarge }) { title, subtitle, icon, actions, scroll ->
                MediumFlexibleTopAppBar(title, subtitle = subtitle.takeIf { shown.subtitle }, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll)
            } + twoRows("large-flexible", "LargeFlexibleTopAppBar", shown, if (shown.subtitle) TopAppBarDefaults.LargeFlexibleAppBarWithSubtitleExpandedHeight else TopAppBarDefaults.LargeFlexibleAppBarWithoutSubtitleExpandedHeight, { type().displaySmall }, { type().titleMedium }) { title, subtitle, icon, actions, scroll ->
                LargeFlexibleTopAppBar(title, subtitle = subtitle.takeIf { shown.subtitle }, navigationIcon = icon, actions = actions, windowInsets = none, scrollBehavior = scroll)
            }
        } +
        listOf(plain, more).map { shown ->
            top("two-rows", "TwoRowsTopAppBar", "subtitle".takeIf { shown.subtitle }, shown, { type().headlineMedium }, { type().labelLarge }) { title, subtitle, icon, actions, _ ->
                TwoRowsTopAppBar({ title() }, subtitle = if (shown.subtitle) ({ subtitle() }) else null, navigationIcon = icon, actions = actions, windowInsets = none)
            }
        }
}

private fun bottom(variant: String?, source: String, action: Boolean = false, make: @Composable (@Composable RowScope.() -> Unit) -> Unit) = Spec(
    kind = "toolbar",
    variant = variant,
    form = if (action) "fab" else "bar",
    source = source,
    states = listOf(emptyList()),
    width = PAGE,
    content = { listOfNotNull(block(ICON), block(ICON), block(FAB).at("action").takeIf { action }) },
    style = { colors("container" to BottomAppBarDefaults.containerColor, "content" to contentColorFor(BottomAppBarDefaults.containerColor)) },
    build = { _, _ ->
        Box(Modifier.width(PAGE.dp)) {
            make {
                Block(ICON, "first")
                Block(ICON, "second")
            }
        }
    },
)

private val below = listOf(
    bottom(null, "BottomAppBar") { items -> BottomAppBar(windowInsets = none, content = items) },
    bottom(null, "BottomAppBar", action = true) { items -> BottomAppBar(items, windowInsets = none, floatingActionButton = { Block(FAB, "fab") }) },
    bottom("flexible", "FlexibleBottomAppBar") { items -> FlexibleBottomAppBar(windowInsets = none, content = items) },
)

val appBarSpecs: List<Spec> = oneRow + taller + below
