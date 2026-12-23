// The texts and the boxes a composable makes itself, as its semantics tree describes them: what
// a case cannot name, because Material 3 does not take it as content.
import androidx.compose.ui.semantics.SemanticsActions
import androidx.compose.ui.semantics.SemanticsNode
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.semantics.getOrNull
import androidx.compose.ui.text.TextLayoutResult

/** A node that shows a text or that can be chosen or pressed. */
private fun describe(node: SemanticsNode, place: (SemanticsNode) -> Map<String, Any>): Map<String, Any>? {
    val config = node.config
    val text = config.getOrNull(SemanticsProperties.EditableText)?.text ?: config.getOrNull(SemanticsProperties.Text)?.joinToString("") { it.text }
    val role = config.getOrNull(SemanticsProperties.Role)?.toString() ?: "Button".takeIf { config.getOrNull(SemanticsActions.OnClick) != null }
    if (text == null && role == null) return null
    val layouts = mutableListOf<TextLayoutResult>()
    config.getOrNull(SemanticsActions.GetTextLayoutResult)?.action?.invoke(layouts)
    return buildMap {
        text?.let { put("text", it) }
        role?.let { put("role", it) }
        config.getOrNull(SemanticsProperties.Selected)?.let { put("selected", it) }
        put("frame", place(node))
        layouts.firstOrNull()?.let { put("style", textStyle(it.layoutInput.style)) }
    }
}

/** Every such node under `roots`, in the order of the tree. */
fun described(roots: List<SemanticsNode>, place: (SemanticsNode) -> Map<String, Any>): List<Map<String, Any>> {
    fun walk(node: SemanticsNode): List<Map<String, Any>> = listOfNotNull(describe(node, place)) + node.children.flatMap(::walk)
    return roots.flatMap(::walk)
}
