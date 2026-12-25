// Draws every case of Cases.kt in light and dark at 1x and 2x, offscreen with ImageComposeScene,
// and writes the pictures and what Compose answers to the directory named first: the frame of
// each composable, where it lays out its texts, the window colors, and a button's style.
// The fonts come from the directory named second: Roboto, the font Material 3 names, so the
// texts are those an Android device draws with its system font. The third argument, `i/n`,
// draws every n-th case from the i-th on, so that several processes share the work; a fourth
// names the kinds to draw, separated by commas, instead of all of them.
import androidx.compose.foundation.interaction.FocusInteraction
import androidx.compose.foundation.interaction.HoverInteraction
import androidx.compose.foundation.interaction.Interaction
import androidx.compose.foundation.interaction.MutableInteractionSource
import androidx.compose.foundation.interaction.PressInteraction
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.LocalMinimumInteractiveComponentSize
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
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
import androidx.compose.ui.input.pointer.PointerButton
import androidx.compose.ui.input.pointer.PointerButtons
import androidx.compose.ui.input.pointer.PointerEventType
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.layout.LayoutCoordinates
import androidx.compose.ui.layout.boundsInWindow
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.platform.LocalFontFamilyResolver
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import org.jetbrains.skia.Surface
import java.io.File
import java.util.Locale
import kotlin.math.roundToInt

/** The look table that describes what this host draws. */
const val LOOK = "compose"

/** Points of window around the composable in each picture. */
const val MARGIN = 8
val scales = listOf(1f, 2f)

/** Frames of animation the host draws before it takes a picture, 16 ms apart: two seconds. */
const val FRAMES = 125

/** The frames for a field with a caret, which shows for 500 ms and hides for 500 ms. At this
 *  time it shows both in a field that has the focus from the start and in a date field, which
 *  takes it after 300 ms. */
const val CARET_FRAMES = 150
const val FRAME_NANOS = 16_000_000L

/** What one scene lays out, read after its last frame. */
class Recorder {
    var window: LayoutCoordinates? = null
    var control: LayoutCoordinates? = null
    val labels = LinkedHashMap<String, LayoutCoordinates>()
    val styles = LinkedHashMap<String, Map<String, Any>>()
    val frames = LinkedHashMap<String, LayoutCoordinates>()
    var style: Map<String, Any>? = null
    var minimumInteractive: Float = 0f
}

val LocalRecorder = staticCompositionLocalOf<Recorder?> { null }

/** A text of a case, whose frame and text style the host records. */
@Composable
fun Label(text: String, modifier: Modifier = Modifier) {
    val recorder = LocalRecorder.current
    val style = textStyle(LocalTextStyle.current)
    SideEffect { recorder?.styles?.put(text, style) }
    Text(text, modifier.onGloballyPositioned { recorder?.labels?.put(text, it) })
}

fun caseId(spec: Spec, states: List<String>) =
    (listOf(if (spec.variant == null) spec.kind else "${spec.kind}.${spec.variant}", LOOK) + listOfNotNull(spec.size, spec.form) + states).joinToString("-")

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
fun Scene(spec: Spec, states: Set<String>, way: Way, recorder: Recorder) {
    val dark = way.dark
    val colors = appColors(dark)
    val source = remember { MutableInteractionSource() }
    LaunchedEffect(Unit) {
        withFrameNanos {}
        val size = recorder.control?.size
        val center = size?.let { Offset(it.width / 2f, it.height / 2f) } ?: Offset.Zero
        interactions(states, center).forEach { source.emit(it) }
    }
    MaterialTheme(colorScheme = colors) {
        val style = spec.style?.invoke(states)
        val minimum = LocalMinimumInteractiveComponentSize.current.value
        SideEffect {
            recorder.style = style
            recorder.minimumInteractive = minimum
        }
        // A surface, as an app's screen is: it gives its content the onSurface content color
        // that a state layer without a color of its own takes.
        Surface(Modifier.onGloballyPositioned { recorder.window = it }, color = colors.surface) {
            Box(Modifier.padding(spec.screen.margin.dp).onGloballyPositioned { recorder.control = it }) {
                val interactive = if (way.padded) LocalMinimumInteractiveComponentSize.current else Dp.Unspecified
                CompositionLocalProvider(LocalRecorder provides recorder, LocalMinimumInteractiveComponentSize provides interactive) {
                    spec.build(states, source)
                }
            }
        }
    }
}

/** A drawn scene: its picture, and what it laid out in points. */
class Drawn(val png: ByteArray, val frame: Map<String, Any>, val labels: List<Map<String, Any>>, val frames: Map<String, Any>, val described: List<Map<String, Any>>, val recorder: Recorder)

/** The part of a picture inside a rectangle, as PNG. */
private fun cut(image: Image, shown: Rect): ByteArray =
    Surface.makeRasterN32Premul(shown.width.roundToInt(), shown.height.roundToInt()).use { surface ->
        surface.canvas.drawImage(image, -shown.left, -shown.top)
        surface.makeImageSnapshot().use { part -> checkNotNull(part.encodeToData(EncodedImageFormat.PNG)).use { it.bytes } }
    }

/** The color of the screen at the corner of a picture, where what is opened over it stands. */
private fun corner(png: ByteArray) =
    Image.makeFromEncoded(png).use { image -> Bitmap.makeFromImage(image).use { hex(Color(it.getColor(0, 0))) } }

/** Presses the middle of the composable with the main button. */
@OptIn(ExperimentalComposeUiApi::class)
private fun press(scene: ImageComposeScene, control: LayoutCoordinates) {
    val middle = control.localToWindow(Offset(control.size.width / 2f, control.size.height / 2f))
    scene.sendPointerEvent(PointerEventType.Press, middle, buttons = PointerButtons(isPrimaryPressed = true), button = PointerButton.Primary)
}

@OptIn(ExperimentalComposeUiApi::class)
fun draw(spec: Spec, states: Set<String>, way: Way, fonts: Fonts): Drawn {
    val recorder = Recorder()
    val scale = way.scale
    val time = FrameTime()
    val scene = ImageComposeScene(
        width = (spec.screen.width * scale).toInt(),
        height = (spec.screen.height * scale).toInt(),
        density = Density(scale),
        coroutineContext = time,
    ) {
        val machine = LocalFontFamilyResolver.current
        CompositionLocalProvider(LocalFontFamilyResolver provides remember(machine) { fonts.over(machine) }) {
            Scene(spec, states, way, recorder)
        }
    }
    try {
        repeat(spec.frames) {
            time.moveTo(it * FRAME_NANOS)
            // Every frame is a picture in Skia's memory, which the garbage collector does not
            // count: unless each is closed here, a run holds tens of gigabytes of them.
            scene.render(it * FRAME_NANOS).close()
            if (it == 0 && spec.pointer && "pressed" in states) press(scene, checkNotNull(recorder.control))
        }
        time.moveTo(spec.frames * FRAME_NANOS)
        val image = scene.render(spec.frames * FRAME_NANOS)
        val window = checkNotNull(recorder.window) { "the window was not laid out" }.size
        val control = checkNotNull(if (spec.opened == null) recorder.control else recorder.frames[spec.opened]) { "the composable was not laid out" }
        val margin = spec.screen.margin * scale
        val shown = if (spec.opened == null) Rect(0f, 0f, window.width.toFloat(), window.height.toFloat()) else control.boundsInWindow().inflate(margin)
        val png = image.use { cut(it, shown) }
        val frame = mapOf("width" to number(control.size.width / scale), "height" to number(control.size.height / scale))
        fun place(part: LayoutCoordinates): Map<String, Any> {
            // Through the window: a popup or a dialog is laid out in a hierarchy of its own.
            val origin = control.localToWindow(Offset.Zero)
            val from = part.localToWindow(Offset.Zero) - origin
            val to = part.localToWindow(Offset(part.size.width.toFloat(), part.size.height.toFloat())) - origin
            return rect(Rect(from / scale, to / scale))
        }
        val labels = recorder.labels.map { (text, at) -> mapOf("frame" to place(at), "text" to checkNotNull(recorder.styles[text])) }
        val origin = control.localToWindow(Offset.Zero)
        val texts = if (!spec.described) emptyList() else described(scene.semanticsOwners.map { it.unmergedRootSemanticsNode }) { node ->
            node.boundsInWindow.translate(-origin).run { rect(Rect(topLeft / scale, bottomRight / scale)) }
        }
        return Drawn(png, frame, labels, recorder.frames.mapValues { place(it.value) }, texts, recorder)
    } finally {
        scene.close()
    }
}

fun main(args: Array<String>) {
    // Material 3 writes its own texts and its dates in the language of the machine.
    Locale.setDefault(Locale.US)
    val out = File(args[0])
    val fonts = Fonts(File(args[1]))
    val (share, shares) = args[2].split("/").map { it.toInt() }
    val kinds = args.getOrNull(3)?.split(",")
    File(out, "pictures").mkdirs()
    val cases = LinkedHashMap<String, Any>()
    var minimumInteractive = 0f
    val wanted = specs.filter { kinds == null || it.kind in kinds }.flatMap { spec -> spec.states.map { spec to it } }
    for ((spec, states) in wanted.filterIndexed { index, _ -> index % shares == share }) {
        cases[caseId(spec, states)] = case(spec, states, fonts, File(out, "pictures")) { minimumInteractive = it }
    }
    val facts = mapOf(
        "system" to mapOf(
            "platform" to "desktop",
            "os" to "${System.getProperty("os.name")} ${System.getProperty("os.arch")}",
            "scales" to scales.map { it.toInt() },
            "minimumInteractiveComponentSize" to number(minimumInteractive),
        ),
        "colors" to mapOf(
            "surface" to mapOf("light" to hex(appColors(false).surface), "dark" to hex(appColors(true).surface)),
            // The content color of the surface under every case.
            "onSurface" to mapOf("light" to hex(appColors(false).onSurface), "dark" to hex(appColors(true).onSurface)),
        ),
        "cases" to cases,
    )
    File(out, "facts-$share.json").writeText(json(facts))
}

/** Draws a case in each scheme and scale, writes its pictures and returns its facts. */
fun case(spec: Spec, states: List<String>, fonts: Fonts, pictures: File, minimumInteractive: (Float) -> Unit): Map<String, Any> {
    val scenes = LinkedHashMap<String, Any>()
    var drawn: Drawn? = null
    for (dark in listOf(false, true)) {
        val scheme = if (dark) "dark" else "light"
        for (scale in scales) {
            val one = draw(spec, states.toSet(), Way(dark, scale), fonts)
            File(pictures, "${caseId(spec, states)}-$scheme@${scale.toInt()}x.png").writeBytes(one.png)
            if (scale == 1f) drawn = one
        }
        val measured = checkNotNull(drawn).recorder
        minimumInteractive(measured.minimumInteractive)
        scenes[scheme] = mapOf("measured" to (measured.style?.let { mapOf("style" to it) } ?: emptyMap())) +
            if (spec.opened == null) emptyMap() else mapOf("window" to corner(checkNotNull(drawn).png))
    }
    val own = draw(spec, states.toSet(), Way(dark = false, scale = 1f, padded = false), fonts)
    return caseFacts(spec, states, checkNotNull(drawn), own, scenes)
}

/** The facts of a case; `own` is the composable drawn without its minimum interactive size,
 *  whose frame is the composable's own when that differs. */
fun caseFacts(spec: Spec, states: List<String>, drawn: Drawn, own: Drawn, scenes: Map<String, Any>): Map<String, Any> = buildMap {
    put("kind", spec.kind)
    spec.variant?.let { put("variant", it) }
    spec.size?.let { put("size", it) }
    put("look", LOOK)
    put("source", spec.source)
    put("states", states)
    put("geometry", if (own.frame == drawn.frame) mapOf("frame" to drawn.frame) else mapOf("frame" to drawn.frame, "ownFrame" to own.frame))
    val parts = buildMap {
        if (drawn.labels.isNotEmpty()) put("labels", drawn.labels)
        if (drawn.frames.isNotEmpty()) put("frames", drawn.frames)
        if (drawn.described.isNotEmpty()) put("described", drawn.described)
    }
    if (parts.isNotEmpty()) put("parts", parts)
    if (spec.texts.isNotEmpty()) put("texts", spec.texts)
    spec.content(states.toSet()).takeIf { it.isNotEmpty() }?.let { pieces -> put("content", pieces.map { it.facts() }) }
    if (spec.numbers.isNotEmpty()) put("numbers", spec.numbers)
    spec.tree?.let { put("tree", it) }
    if (spec.screen.margin != MARGIN) put("margin", spec.screen.margin)
    // The light of a shadow stands above the middle of the screen's top edge.
    if (spec.screen.width != Screen().width || spec.screen.height != Screen().height) {
        put("screen", mapOf("width" to spec.screen.width, "height" to spec.screen.height))
    }
    listOf("width" to spec.width, "height" to spec.height).mapNotNull { (name, given) -> given?.let { name to it } }.takeIf { it.isNotEmpty() }?.let { put("given", it.toMap()) }
    put("scenes", scenes)
}
