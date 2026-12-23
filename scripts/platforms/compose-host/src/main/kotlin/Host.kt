// Draws every case of Cases.kt in light and dark at 1x and 2x, offscreen with ImageComposeScene,
// and writes the pictures and what Compose answers to the directory named first: the frame of
// each composable, where it lays out its texts, the window colors, and a button's style.
// The fonts come from the directory named second: Roboto, the font Material 3 names, so the
// texts are those an Android device draws with its system font.
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.SideEffect
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import kotlinx.coroutines.Dispatchers
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Surface
import java.io.File

/** The look table that describes what this host draws. */
const val LOOK = "compose"

/** Points of window around the composable in each picture. */
const val MARGIN = 8
val scales = listOf(1f, 2f)

/** Frames of animation the host draws before it takes a picture, 16 ms apart: two seconds. */
const val FRAMES = 125
const val FRAME_NANOS = 16_000_000L

/** What one scene lays out, read after its last frame. */
class Recorder {
    var window: LayoutCoordinates? = null
    var control: LayoutCoordinates? = null
    val labels = LinkedHashMap<String, LayoutCoordinates>()
    var style: Map<String, Any>? = null
    var minimumInteractive: Float = 0f
}

val LocalRecorder = staticCompositionLocalOf<Recorder?> { null }

/** A text of a case, whose frame the host records. */
@Composable
fun Label(text: String) {
    val recorder = LocalRecorder.current
    Text(text, Modifier.onGloballyPositioned { recorder?.labels?.put(text, it) })
}

fun caseId(spec: Spec, states: List<String>) =
    (listOf(if (spec.variant == null) spec.kind else "${spec.kind}.${spec.variant}", LOOK) + states).joinToString("-")

/** The interactions that put a composable in the model's states, pressed at its center. */
fun interactions(states: Set<String>, center: Offset): List<Interaction> = buildList {
    if ("hovered" in states) add(HoverInteraction.Enter())
    if ("focused" in states) add(FocusInteraction.Focus())
    if ("pressed" in states) add(PressInteraction.Press(center))
}

/** How a scene is drawn: in which scheme and scale, and whether Material 3 pads the composable
 *  to its minimum interactive size, as it does by default. */
data class Way(val dark: Boolean, val scale: Float, val padded: Boolean = true)

@Composable
fun Scene(spec: Spec, states: Set<String>, way: Way, theme: Theme, recorder: Recorder) {
    val dark = way.dark
    val colors = if (dark) darkColorScheme() else lightColorScheme()
    val source = remember { MutableInteractionSource() }
    LaunchedEffect(Unit) {
        withFrameNanos {}
        val size = recorder.control?.size
        val center = size?.let { Offset(it.width / 2f, it.height / 2f) } ?: Offset.Zero
        interactions(states, center).forEach { source.emit(it) }
    }
    MaterialTheme(colorScheme = colors, typography = theme.typography) {
        val style = spec.style?.invoke(states)
        val minimum = LocalMinimumInteractiveComponentSize.current.value
        SideEffect {
            recorder.style = style
            recorder.minimumInteractive = minimum
        }
        // A surface, as an app's screen is: it gives its content the onSurface content color
        // that a state layer without a color of its own takes.
        Surface(Modifier.onGloballyPositioned { recorder.window = it }, color = colors.surface) {
            Box(Modifier.padding(MARGIN.dp).onGloballyPositioned { recorder.control = it }) {
                val interactive = if (way.padded) LocalMinimumInteractiveComponentSize.current else Dp.Unspecified
                CompositionLocalProvider(LocalRecorder provides recorder, LocalMinimumInteractiveComponentSize provides interactive) {
                    spec.build(states, source)
                }
            }
        }
    }
}

/** A drawn scene: its picture, and what it laid out in points. */
class Drawn(val png: ByteArray, val frame: Map<String, Any>, val labels: List<Map<String, Any>>, val recorder: Recorder)

@OptIn(ExperimentalComposeUiApi::class)
fun draw(spec: Spec, states: Set<String>, way: Way, theme: Theme): Drawn {
    val recorder = Recorder()
    val scale = way.scale
    val scene = ImageComposeScene(
        width = (640 * scale).toInt(),
        height = (320 * scale).toInt(),
        density = Density(scale),
        coroutineContext = Dispatchers.Unconfined,
    ) { Scene(spec, states, way, theme, recorder) }
    try {
        repeat(FRAMES) { scene.render(it * FRAME_NANOS) }
        val image = scene.render(FRAMES * FRAME_NANOS)
        val window = checkNotNull(recorder.window) { "the window was not laid out" }.size
        val control = checkNotNull(recorder.control) { "the composable was not laid out" }
        val surface = Surface.makeRasterN32Premul(window.width, window.height)
        surface.canvas.drawImage(image, 0f, 0f)
        val png = checkNotNull(surface.makeImageSnapshot().encodeToData(EncodedImageFormat.PNG)).bytes
        val frame = mapOf("width" to number(control.size.width / scale), "height" to number(control.size.height / scale))
        val labels = recorder.labels.values.map { text ->
            val box = control.localBoundingBoxOf(text)
            mapOf("frame" to rect(Rect(box.left / scale, box.top / scale, box.right / scale, box.bottom / scale)))
        }
        return Drawn(png, frame, labels, recorder)
    } finally {
        scene.close()
    }
}

fun main(args: Array<String>) {
    val out = File(args[0])
    val theme = Theme(File(args[1]))
    File(out, "pictures").mkdirs()
    val cases = LinkedHashMap<String, Any>()
    var minimumInteractive = 0f
    for (spec in specs) {
        for (states in spec.states) {
            val id = caseId(spec, states)
            val scenes = LinkedHashMap<String, Any>()
            var drawn: Drawn? = null
            for (dark in listOf(false, true)) {
                val name = "$id-${if (dark) "dark" else "light"}"
                for (scale in scales) {
                    val one = draw(spec, states.toSet(), Way(dark, scale), theme)
                    File(out, "pictures/$name@${scale.toInt()}x.png").writeBytes(one.png)
                    if (scale == 1f) drawn = one
                }
                val measured = checkNotNull(drawn).recorder
                minimumInteractive = measured.minimumInteractive
                scenes[if (dark) "dark" else "light"] = mapOf("measured" to (measured.style?.let { mapOf("style" to it) } ?: emptyMap()))
            }
            val own = draw(spec, states.toSet(), Way(dark = false, scale = 1f, padded = false), theme)
            cases[id] = caseFacts(spec, states, checkNotNull(drawn), own, scenes)
        }
    }
    val facts = mapOf(
        "system" to mapOf(
            "platform" to "desktop",
            "os" to "${System.getProperty("os.name")} ${System.getProperty("os.arch")}",
            "scales" to scales.map { it.toInt() },
            "minimumInteractiveComponentSize" to number(minimumInteractive),
        ),
        "colors" to mapOf("surface" to mapOf("light" to hex(lightColorScheme().surface), "dark" to hex(darkColorScheme().surface))),
        "cases" to cases,
    )
    File(out, "facts.json").writeText(json(facts))
    println("compose host: drew ${cases.size} cases")
}

/** The facts of a case; `own` is the composable drawn without its minimum interactive size,
 *  whose frame is the composable's own when that differs. */
fun caseFacts(spec: Spec, states: List<String>, drawn: Drawn, own: Drawn, scenes: Map<String, Any>): Map<String, Any> = buildMap {
    put("kind", spec.kind)
    spec.variant?.let { put("variant", it) }
    put("look", LOOK)
    put("source", spec.source)
    put("states", states)
    put("geometry", if (own.frame == drawn.frame) mapOf("frame" to drawn.frame) else mapOf("frame" to drawn.frame, "ownFrame" to own.frame))
    if (drawn.labels.isNotEmpty()) put("parts", mapOf("labels" to drawn.labels))
    if (spec.texts.isNotEmpty()) put("texts", spec.texts)
    if (spec.numbers.isNotEmpty()) put("numbers", spec.numbers)
    spec.width?.let { put("given", mapOf("width" to it)) }
    put("scenes", scenes)
}
