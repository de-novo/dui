// Cases that set one style value each through Compose's own API, with a visible effect. Next to
// its composable each case names the functions and arguments that the model needs, as the facts
// of scripts/platforms/convert.mjs, so the comparison proves the converted value and not one
// that was written for it.
package dui.host

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.BlurredEdgeTreatment
import androidx.compose.ui.draw.blur
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.blur.BlurRadiusSpec
import androidx.compose.ui.platform.LocalCursorBlinkEnabled
import androidx.compose.ui.text.SpanStyle
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.buildAnnotatedString
import androidx.compose.ui.text.font.Font
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontSynthesis
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.LineHeightStyle
import androidx.compose.ui.text.style.TextMotion
import androidx.compose.ui.text.withStyle
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import java.io.File

typealias Piece = Map<String, Any>

class StyleCase(
    val name: String,
    /** The function and the arguments that set the value. */
    val source: String,
    /** The elements of the model with their facts. */
    val tree: Piece,
    val states: List<String> = emptyList(),
    val build: @Composable () -> Unit,
)

val blue = Color(0xff204080)
val red = Color(0xffc04020)
val green = Color(0xff208040)
val sand = Color(0xffffe8d0)

/** A color as the bytes that a fact holds. */
fun bytes(color: Color) = listOf(color.red, color.green, color.blue, color.alpha).map { (it * 255).toInt() }

fun given(value: Any) = mapOf("value" to value)
fun dp(value: Number) = mapOf("value" to value, "unit" to "dp")
fun fact(path: String, value: Any, unit: String? = null): Map<String, Any> =
    mapOf("path" to "androidx.compose.$path", "value" to value) + (unit?.let { mapOf("unit" to it) } ?: emptyMap())

/** One element of the model: a composable, its facts, and what it holds. */
fun element(tag: String, facts: List<Map<String, Any>>, children: List<Piece> = emptyList(), text: String? = null, more: Piece = emptyMap()): Piece = buildMap {
    put("tag", tag)
    put("facts", facts)
    if (children.isNotEmpty()) put("children", children)
    if (text != null) put("text", text)
    putAll(more)
}

fun width(value: Number) = fact("foundation.layout.SizeKt.width", value, "dp")
/** Room around a composable that paints past its own edges: a view cuts what its composables paint outside. */
fun roomy(piece: Piece) = element("Box", listOf(fact("foundation.layout.PaddingKt.padding", mapOf("all" to dp(ROOM)))), listOf(piece))
const val ROOM = 8

fun height(value: Number) = fact("foundation.layout.SizeKt.height", value, "dp")
fun fill(color: Color) = fact("foundation.BackgroundKt.background", mapOf("color" to given(bytes(color))))
fun block(color: Color, width: Number, height: Number, more: List<Map<String, Any>> = emptyList()) =
    element("Box", listOf(width(width), height(height), fill(color)) + more)

/** The text style of the cases, and its facts. */
fun style(size: Int, line: Int, mode: LineHeightStyle.Mode = LineHeightStyle.Mode.Fixed, trim: LineHeightStyle.Trim = LineHeightStyle.Trim.None) = TextStyle(
    color = blue, fontSize = size.sp, lineHeight = line.sp, letterSpacing = 0.sp, fontFamily = FontFamily.SansSerif,
    lineHeightStyle = LineHeightStyle(LineHeightStyle.Alignment.Center, trim, mode),
)
fun styled(size: Int, line: Int, mode: String = "Fixed", trim: String = "None") = listOf(
    fact("ui.text.TextStyle.fontFamily", "SansSerif"),
    fact("ui.text.TextStyle.lineHeightStyle", mapOf("mode" to given(mode), "alignment" to given("Center"), "trim" to given(trim))),
    fact("ui.text.TextStyle.color", bytes(blue)),
    fact("ui.text.TextStyle.fontSize", size, "sp"),
    fact("ui.text.TextStyle.lineHeight", line, "sp"),
    fact("ui.text.TextStyle.letterSpacing", 0, "sp"),
)

private val WORDS = listOf("Hamburg letters over some more ", "wrap", " it")

/**
 * Lines of 16 sp, lower or higher than the font, and a taller word in the last of them. A line
 * after it would keep its height in the mode PerLine: Android's `StaticLayout` starts a line with
 * the metrics that the mode gave the one before, as the source of the mode notes.
 */
private fun lineHeightMode(name: String, mode: LineHeightStyle.Mode, line: Int, trim: String) = mode.toString().substringAfterLast('.').let { word ->
    StyleCase(
        "line_height_$name",
        "TextStyle(lineHeight = $line.sp, lineHeightStyle = LineHeightStyle(Center, $trim, $word))",
        roomy(
            element(
                "Text",
                styled(16, line, word, trim) + width(120),
                WORDS.map { text -> element("Span", if (text == "wrap") listOf(fact("ui.text.SpanStyle.fontSize", 22, "sp")) else emptyList(), text = text) },
            ),
        ),
    ) {
        BasicText(
            buildAnnotatedString {
                append(WORDS[0])
                withStyle(SpanStyle(fontSize = 22.sp)) { append(WORDS[1]) }
                append(WORDS[2])
            },
            Modifier.padding(ROOM.dp).width(120.dp),
            style(16, line, mode, if (trim == "Both") LineHeightStyle.Trim.Both else LineHeightStyle.Trim.None),
        )
    }
}
private val lineHeights = listOf(
    "fixed" to LineHeightStyle.Mode.Fixed, "minimum" to LineHeightStyle.Mode.Minimum, "tight" to LineHeightStyle.Mode.Tight, "per_line" to LineHeightStyle.Mode.PerLine,
).flatMap { (name, mode) ->
    listOf(lineHeightMode("${name}_low", mode, 14, "Both"), lineHeightMode("${name}_low_whole", mode, 14, "None"), lineHeightMode("${name}_high", mode, 23, "None"))
}

/** A family of one upright face of the usual weight: any other face of it is a made one. */
private val singleFace by lazy { FontFamily(Font(File(System.getProperty("dui.fonts"), "ComingSoon.ttf"))) }

private fun synthesis(name: String, synthesis: FontSynthesis) = StyleCase(
    "font_synthesis_$name",
    "TextStyle(fontSynthesis = FontSynthesis.${name.replaceFirstChar { it.uppercase() }}, fontStyle = Italic, fontWeight = Black)",
    element(
        "Text",
        styled(20, 26).drop(1) + fact("ui.text.TextStyle.fontWeight", 900) + fact("ui.text.TextStyle.fontStyle", "Italic") +
            fact("ui.text.TextStyle.fontSynthesis", name.replaceFirstChar { it.uppercase() }),
        text = "Hamburg",
        more = mapOf("family" to "Coming Soon"),
    ),
) {
    BasicText("Hamburg", style = style(20, 26).copy(fontFamily = singleFace, fontWeight = FontWeight.Black, fontStyle = FontStyle.Italic, fontSynthesis = synthesis))
}

private fun motion(name: String, motion: TextMotion) = StyleCase(
    "text_motion_$name",
    "TextStyle(textMotion = TextMotion.${name.replaceFirstChar { it.uppercase() }})",
    element("Text", styled(13, 20) + fact("ui.text.TextStyle.textMotion", name.replaceFirstChar { it.uppercase() }), text = "Illuminating"),
) {
    BasicText("Illuminating", style = style(13, 20).copy(textMotion = motion))
}

private val caret = StyleCase(
    "caret_color",
    "BasicTextField(cursorBrush = SolidColor(red))",
    element(
        "input",
        styled(20, 26) + width(120) + fact("foundation.text.BasicTextFieldKt.BasicTextField", mapOf("cursorBrush" to given(bytes(red)))),
        more = mapOf("value" to "Him", "states" to listOf("focused")),
    ),
    states = listOf("focused"),
) {
    val focus = remember { FocusRequester() }
    // A cursor that blinks is there in one picture and not in the next.
    CompositionLocalProvider(LocalCursorBlinkEnabled provides false) {
        BasicTextField("Him", {}, Modifier.width(120.dp).focusRequester(focus), textStyle = style(20, 26), cursorBrush = SolidColor(red))
    }
    LaunchedEffect(Unit) { focus.requestFocus() }
}

private val percentCorners = StyleCase(
    "percent_corners",
    "RoundedCornerShape(30)",
    element(
        "Box",
        listOf(
            width(90), height(40),
            fact(
                "foundation.BackgroundKt.background",
                mapOf("color" to given(bytes(blue)), "shape" to given(mapOf("shape" to "RoundedCornerShape", "corners" to listOf("topStart", "topEnd", "bottomEnd", "bottomStart").associateWith { mapOf("value" to 30, "unit" to "percent") }))),
            ),
        ),
    ),
) {
    Box(Modifier.size(90.dp, 40.dp).background(blue, RoundedCornerShape(30)))
}

private val flow = StyleCase(
    "flow_row",
    "FlowRow(maxItemsInEachRow = 2)",
    element(
        "FlowRow",
        listOf(width(120), fact("foundation.layout.FlowLayoutKt.FlowRow", mapOf("maxItemsInEachRow" to given(2)))),
        listOf(block(blue, 20, 16), block(red, 24, 16), block(green, 28, 16), block(blue, 22, 16), block(red, 26, 16)),
    ),
) {
    FlowRow(Modifier.width(120.dp), maxItemsInEachRow = 2) {
        for ((color, width) in listOf(blue to 20, red to 24, green to 28, blue to 22, red to 26)) Box(Modifier.size(width.dp, 16.dp).background(color))
    }
}

/** Two bars that a blur of a changing radius softens. */
private fun ramp(name: String, source: String, spec: Map<String, Any>, blur: BlurRadiusSpec) = StyleCase(
    "blur_$name",
    "Modifier.blur(BlurRadiusSpec.$source, BlurredEdgeTreatment.Unbounded)",
    roomy(element("Column", listOf(fact("ui.draw.BlurScope.blurRadiusSpec", spec)), listOf(block(blue, 80, 20), block(sand, 80, 20), block(red, 80, 20)))),
) {
    Column(Modifier.padding(ROOM.dp).blur(blur, BlurredEdgeTreatment.Unbounded)) {
        for (color in listOf(blue, sand, red)) Box(Modifier.size(80.dp, 20.dp).background(color))
    }
}

val styleCases: List<StyleCase> = listOf(
    synthesis("none", FontSynthesis.None),
    synthesis("weight", FontSynthesis.Weight),
    synthesis("style", FontSynthesis.Style),
    synthesis("all", FontSynthesis.All),
    motion("static", TextMotion.Static),
    motion("animated", TextMotion.Animated),
    caret,
    percentCorners,
    flow,
    ramp("vertical", "verticalGradient(0.dp, 12.dp)", mapOf("type" to "linear", "line" to "vertical", "startRadius" to dp(0), "endRadius" to dp(12)), BlurRadiusSpec.verticalGradient(0.dp, 12.dp)),
    ramp("horizontal", "horizontalGradient(8.dp, 0.dp)", mapOf("type" to "linear", "line" to "horizontal", "startRadius" to dp(8), "endRadius" to dp(0)), BlurRadiusSpec.horizontalGradient(8.dp, 0.dp)),
) + lineHeights + textCases + lightCases
