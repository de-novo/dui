// The cases of a search bar, of one at the top of a page with icons beside it, and of an expanded
// one: the panel under a docked search bar, and the view that covers the screen. Both are laid over the app: the panel in a room of its own, the view over
// the whole screen.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.text.input.rememberTextFieldState
import androidx.compose.material3.AppBarWithSearch
import androidx.compose.material3.ExpandedDockedSearchBar
import androidx.compose.material3.ExpandedDockedSearchBarWithGap
import androidx.compose.material3.ExpandedFullScreenContainedSearchBar
import androidx.compose.material3.ExpandedFullScreenSearchBar
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.ExperimentalMaterial3ExpressiveApi
import androidx.compose.material3.SearchBar
import androidx.compose.material3.SearchBarColors
import androidx.compose.material3.SearchBarDefaults
import androidx.compose.material3.SearchBarState
import androidx.compose.material3.SearchBarValue
import androidx.compose.material3.TopSearchBar
import androidx.compose.material3.rememberContainedSearchBarState
import androidx.compose.material3.rememberSearchBarScrollState
import androidx.compose.material3.rememberSearchBarState
import androidx.compose.material3.rememberSearchBarWithGapState
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.platform.LocalFocusManager
import androidx.compose.ui.unit.dp

private const val ICON = 24
private const val ROOM_WIDTH = 400
private const val ROOM_HEIGHT = 280

/** A screen the panel under a docked bar has room on: Compose keeps it under two thirds. */
private val app = Screen(ROOM_WIDTH + 2 * MARGIN, 640)

/** A screen the view covers. */
private val covered = Screen(ROOM_WIDTH, ROOM_HEIGHT, margin = 0)

@Composable
private fun Input(state: SearchBarState, hasIcon: Boolean = true) {
    SearchBarDefaults.InputField(
        textFieldState = rememberTextFieldState("tea"),
        searchBarState = state,
        onSearch = {},
        modifier = Modifier.part("input"),
        leadingIcon = if (hasIcon) ({ Block(ICON, "leadingIcon") }) else null,
    )
}

/** A result under the bar. The expanded bar takes the focus; the host gives it back, so that
 *  no caret is drawn. */
@Composable
private fun Result() {
    val focus = LocalFocusManager.current
    LaunchedEffect(Unit) {
        repeat(FRAMES / 2) { withFrameNanos {} }
        focus.clearFocus()
    }
    Box(Modifier.part("result").fillMaxWidth()) { Label("Tea shops") }
}

@Composable
private fun searchStyle(colors: SearchBarColors): Map<String, Any> = colors.run {
    colors(
        "container" to containerColor, "divider" to dividerColor,
        "text" to inputFieldColors.focusedTextColor, "leadingIcon" to inputFieldColors.focusedLeadingIconColor,
        "input" to inputFieldColors.focusedContainerColor, "fullScreenContained" to SearchBarDefaults.fullScreenContainedSearchBarColor,
        "scrim" to SearchBarDefaults.dockedDropdownScrimColor,
    )
} + mapOf(
    "inputHeight" to number(SearchBarDefaults.InputFieldHeight.value),
    "gap" to number(SearchBarDefaults.dockedDropdownGapSize.value),
    "corners" to Size(360f, 240f).let { size ->
        mapOf("docked" to corner(SearchBarDefaults.dockedShape, size), "dropdown" to corner(SearchBarDefaults.dockedDropdownShape, size))
    },
)

private typealias Expanded = @Composable (SearchBarState, @Composable () -> Unit, @Composable () -> Unit) -> Unit

private fun search(variant: String, source: String, screen: Screen, state: @Composable () -> SearchBarState, make: Expanded) = Spec(
    kind = "search-view",
    variant = variant,
    source = source,
    states = listOf(emptyList()),
    content = { listOf(block(ICON).at("leading-icon"), words("tea").at("text"), words("Tea shops")) },
    described = true,
    screen = screen,
    style = { searchStyle(if (variant == "contained") SearchBarDefaults.containedColors(state()) else SearchBarDefaults.colors()) },
    build = { _, _ ->
        val shown = state()
        Box(Modifier.size(ROOM_WIDTH.dp, ROOM_HEIGHT.dp)) {
            SearchBar(shown, { Input(shown) })
            make(shown, { Input(shown) }) { Result() }
        }
    },
)

private fun field(form: String?, text: String, icon: Boolean) = Spec(
    kind = "search-field",
    form = form,
    source = "SearchBar",
    states = listOf(emptyList()),
    texts = mapOf((if (text.isEmpty()) "placeholder" else "string") to text.ifEmpty { "Search" }),
    content = { listOfNotNull(block(ICON).at("leading-icon").takeIf { icon }) },
    described = true,
    width = 360,
    build = { _, _ ->
        val state = rememberSearchBarState()
        SearchBar(state, {
            SearchBarDefaults.InputField(
                textFieldState = rememberTextFieldState(text),
                searchBarState = state,
                onSearch = {},
                placeholder = { Label("Search", Modifier.part("text")) },
                leadingIcon = if (icon) ({ Block(ICON, "leadingIcon") }) else null,
            )
        })
    },
)

/** How a bar at the top of a page is shown: `room`, how wide the search bar in it is, in dp. */
private class Top(val page: Int = 360, val room: Int, val leading: Boolean = false, val actions: Int = 0, val isScrolled: Boolean = false)

@Composable
private fun topStyle(): Map<String, Any> = SearchBarDefaults.appBarWithSearchColors().run {
    colors("container" to appBarContainerColor, "scrolled" to scrolledAppBarContainerColor, "navigation" to appBarNavigationIconColor, "actions" to appBarActionIconColor, "bar" to searchBarColors.containerColor, "scrolledBar" to scrolledSearchBarContainerColor)
}

/** The bar at the top of a page, with a page that has scrolled under it farther than it is high. */
private fun top(variant: String, source: String, form: String?, shown: Top) = Spec(
    kind = "navigation-bar",
    variant = variant,
    form = form,
    source = source,
    states = listOf(emptyList()),
    numbers = if (shown.isScrolled) mapOf("scrolled" to 1) else emptyMap(),
    width = shown.page,
    content = {
        val numbers = if (shown.isScrolled) mapOf("scrolled" to 1) else emptyMap()
        listOfNotNull(
            block(ICON).at("leading").takeIf { shown.leading },
            inner("search-field", content = listOf(words("tea").at("text")), width = shown.room, numbers = numbers).at("content"),
        ) + List(shown.actions) { block(ICON).at("actions") }
    },
    style = { topStyle() },
    build = { _, _ ->
        val state = rememberSearchBarState()
        val scroll = if (shown.isScrolled) SearchBarDefaults.enterAlwaysSearchBarScrollBehavior(rememberSearchBarScrollState(initialContentOffset = -400f)) else null
        val none = WindowInsets(0, 0, 0, 0)
        Box(Modifier.width(shown.page.dp)) {
            if (variant == "top-search") {
                @Suppress("DEPRECATION")
                TopSearchBar(state, { Input(state, false) }, windowInsets = none, scrollBehavior = scroll)
            } else {
                AppBarWithSearch(
                    state,
                    { Input(state, false) },
                    navigationIcon = if (shown.leading) ({ Block(ICON, "leading") }) else null,
                    actions = if (shown.actions > 0) ({ repeat(shown.actions) { Block(ICON, if (it == 0) "actions" else "actions$it") } }) else null,
                    windowInsets = none,
                    scrollBehavior = scroll,
                )
            }
        }
    },
)

private val tops = listOf(
    top("search", "AppBarWithSearch", null, Top(room = 344)),
    top("search", "AppBarWithSearch", "icons", Top(room = 360 - 16 - 2 * 28 - ICON, leading = true, actions = 2)),
    top("search", "AppBarWithSearch", "scrolled", Top(room = 344, isScrolled = true)),
    top("search", "AppBarWithSearch", "wide", Top(page = 600, room = 360, leading = true)),
    top("top-search", "TopSearchBar", null, Top(room = 344)),
)

val searchSpecs: List<Spec> = tops + listOf(field(null, "", false), field("icon", "", true), field("text", "tea", false)) + listOf(
    search("docked", "ExpandedDockedSearchBar", app, { rememberSearchBarState(SearchBarValue.Expanded) }) { state, input, content ->
        ExpandedDockedSearchBar(state, input, Modifier.part("view")) { content() }
    },
    search("docked-gap", "ExpandedDockedSearchBarWithGap", app, { rememberSearchBarWithGapState(SearchBarValue.Expanded) }) { state, input, content ->
        ExpandedDockedSearchBarWithGap(state, input, Modifier.part("view")) { content() }
    },
    search("full-screen", "ExpandedFullScreenSearchBar", covered, { rememberSearchBarState(SearchBarValue.Expanded) }) { state, input, content ->
        ExpandedFullScreenSearchBar(state, input, Modifier.part("view")) { content() }
    },
    search("contained", "ExpandedFullScreenContainedSearchBar", covered, { rememberContainedSearchBarState(SearchBarValue.Expanded) }) { state, input, content ->
        ExpandedFullScreenContainedSearchBar(state, input, Modifier.part("view")) { content() }
    },
)
