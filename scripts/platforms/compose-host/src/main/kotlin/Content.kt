// The content the host puts into a composable, drawn so that its place shows and described so
// that a comparison can put the same content into a control: a text, a solid block where an app
// puts an icon, or another composable. A description is a fact of the measured file.
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.size
import androidx.compose.material3.LocalContentColor
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.dp

/** Records the frame of a part of a case under a name. */
@Composable
fun Modifier.part(name: String): Modifier {
    val recorder = LocalRecorder.current
    return onGloballyPositioned { recorder?.frames?.put(name, it) }
}

/** A solid square in the content color, where an app puts an icon of this size. */
@Composable
fun Block(size: Int, name: String = "block") {
    Box(Modifier.part(name).size(size.dp).background(LocalContentColor.current))
}

/** The square where the composable hands its icon the color to take. */
@Composable
fun Tinted(size: Int, color: Color, name: String) {
    CompositionLocalProvider(LocalContentColor provides color) { Block(size, name) }
}

/** A piece of a composable's content; `slot` is the control's slot when it has a name. */
class Piece(private val facts: Map<String, Any>) {
    fun facts(): Map<String, Any> = facts

    fun at(slot: String) = Piece(facts + mapOf("slot" to slot))
}

fun words(text: String) = Piece(mapOf("text" to text))

fun block(size: Int) = Piece(mapOf("block" to size))

/** All of the room there is, in the content color, as a picture covers it. */
fun cover() = Piece(mapOf("cover" to true))

/** A room of this width, in dp, with one piece in it. */
fun room(width: Double, piece: Piece) = Piece(mapOf("holds" to listOf(piece.facts()), "width" to width))

/** Another composable in this one. `width`: the width that this one gives it, in dp. */
fun inner(kind: String, variant: String? = null, states: List<String> = emptyList(), content: List<Piece>, width: Int? = null, numbers: Map<String, Int> = emptyMap()) = Piece(
    buildMap {
        put("kind", kind)
        variant?.let { put("variant", it) }
        if (states.isNotEmpty()) put("states", states)
        width?.let { put("width", it) }
        if (numbers.isNotEmpty()) put("numbers", numbers)
        put("content", content.map { it.facts() })
    },
)
