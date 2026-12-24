// The cases of a search bar, and of an expanded one: the panel under a docked search bar, and the view that
// covers the screen. Both are laid over the app: the panel in a room of its own, the view over
// the whole screen.
@file:OptIn(ExperimentalMaterial3Api::class, ExperimentalMaterial3ExpressiveApi::class)

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.input.rememberTextFieldState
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
import androidx.compose.material3.rememberContainedSearchBarState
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
private fun Input(state: SearchBarState) {
    SearchBarDefaults.InputField(
        textFieldState = rememberTextFieldState("tea"),
        searchBarState = state,
        onSearch = {},
        modifier = Modifier.part("input"),
        leadingIcon = { Block(ICON, "leadingIcon") },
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

val searchSpecs: List<Spec> = listOf(field(null, "", false), field("icon", "", true), field("text", "tea", false)) + listOf(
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
