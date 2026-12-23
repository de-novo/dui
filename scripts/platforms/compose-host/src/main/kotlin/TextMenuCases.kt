// The cases of the menu a selected text opens under a mouse: the dropdown of Compose
// Foundation, whose items an app adds with `TextContextMenuBuilderScope`. Foundation keeps the
// composable to itself, so the host reaches past its visibility to draw it alone.
@file:Suppress("INVISIBLE_MEMBER", "INVISIBLE_REFERENCE")

import androidx.compose.foundation.contextmenu.ContextMenuColumnBuilder
import androidx.compose.foundation.contextmenu.ContextMenuScope
import androidx.compose.foundation.contextmenu.ContextMenuSpec
import androidx.compose.foundation.contextmenu.DefaultContextMenuColors
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier

private const val ICON = 24
private const val VARIANT = "text"

@Composable
private fun menuStyle(): Map<String, Any> = DefaultContextMenuColors.run {
    colors(
        "container" to backgroundColor, "text" to textColor, "icon" to iconColor,
        "disabledText" to disabledTextColor, "disabledIcon" to disabledIconColor,
    )
} + ContextMenuSpec.run {
    mapOf(
        "elevation" to number(MenuContainerElevation.value), "corner" to number(CornerRadius.value), "minWidth" to number(ContainerWidthMin.value),
        "maxWidth" to number(ContainerWidthMax.value), "divider" to number(DividerHeight.value), "dividerRoom" to number(DividerVerticalPadding.value),
    )
}

private fun menu(form: String?, content: List<Piece>, items: ContextMenuScope.() -> Unit) = Spec(
    kind = "menu",
    variant = VARIANT,
    form = form,
    source = "TextContextMenuBuilderScope",
    states = listOf(emptyList()),
    described = true,
    content = { content },
    style = { menuStyle() },
    build = { _, _ -> ContextMenuColumnBuilder(Modifier, DefaultContextMenuColors) { items() } },
)

private fun item(vararg states: String, content: List<Piece>) = inner("menu-item", VARIANT, states.toList(), content)

val textMenuSpecs: List<Spec> = listOf(
    menu(null, listOf(item(content = listOf(words("Copy").at("label"))))) { item({ "Copy" }) {} },
    menu(
        "parts",
        listOf(
            item(content = listOf(block(ICON).at("icon"), words("Copy").at("label"))),
            inner("menu-separator", VARIANT, content = emptyList()),
            item("disabled", content = listOf(block(ICON).at("icon"), words("Paste as plain text").at("label"))),
        ),
    ) {
        item({ "Copy" }, leadingIcon = { Tinted(ICON, it, "icon") }) {}
        separator()
        item({ "Paste as plain text" }, enabled = false, leadingIcon = { Tinted(ICON, it, "disabledIcon") }) {}
    },
)
