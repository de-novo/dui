package sh.dui.render

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Matrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.PathFillType
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import kotlin.math.abs
import kotlin.math.acos
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.hypot
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin
import kotlin.math.sqrt
import kotlin.math.tan

private data class SvgPaintState(
    val fill: String? = "#000000",
    val stroke: String? = "none",
    val strokeWidth: Float = 1f,
    val fillOpacity: Float = 1f,
    val strokeOpacity: Float = 1f,
    val opacity: Float = 1f,
    val fillRule: String = "nonzero",
    val lineCap: StrokeCap = StrokeCap.Butt,
    val lineJoin: StrokeJoin = StrokeJoin.Miter,
    val dash: FloatArray? = null,
    val dashOffset: Float = 0f,
)

private data class SvgAffine(val a: Float, val b: Float, val c: Float, val d: Float, val e: Float, val f: Float) {
    fun times(other: SvgAffine) = SvgAffine(
        a = a * other.a + c * other.b,
        b = b * other.a + d * other.b,
        c = a * other.c + c * other.d,
        d = b * other.c + d * other.d,
        e = a * other.e + c * other.f + e,
        f = b * other.e + d * other.f + f,
    )

    fun toComposeMatrix(): Matrix {
        val matrix = Matrix()
        matrix[0, 0] = a
        matrix[0, 1] = c
        matrix[0, 3] = e
        matrix[1, 0] = b
        matrix[1, 1] = d
        matrix[1, 3] = f
        matrix[2, 2] = 1f
        matrix[3, 3] = 1f
        return matrix
    }

    companion object {
        val Identity = SvgAffine(1f, 0f, 0f, 1f, 0f, 0f)
    }
}

private fun literalScalar(expr: Expr?): String? {
    val literal = expr as? Expr.Literal ?: return null
    return when (val value = literal.value) {
        is JsonValue.StringVal -> value.value
        is JsonValue.NumberVal -> if (value.value % 1.0 == 0.0) value.value.toInt().toString() else value.value.toString()
        is JsonValue.Bool -> value.value.toString()
        else -> null
    }
}

private fun svgNumber(expr: Expr?): Float? {
    val text = literalScalar(expr)?.trim() ?: return null
    val match = Regex("^[+-]?(?:(?:\\d+\\.\\d*)|(?:\\.\\d+)|(?:\\d+))(?:[eE][+-]?\\d+)?").find(text) ?: return null
    val suffix = text.substring(match.value.length).trim()
    if (suffix.isNotEmpty() && suffix != "px") return null
    return match.value.toFloatOrNull()
}

private fun svgNumberList(text: String): List<Float> =
    Regex("[+-]?(?:(?:\\d+\\.\\d*)|(?:\\.\\d+)|(?:\\d+))(?:[eE][+-]?\\d+)?")
        .findAll(text).mapNotNull { it.value.toFloatOrNull() }.toList()

private fun prop(props: Map<String, Expr>, camel: String): Expr? = props[camel] ?: props[svgAttributeName(camel)]

private fun svgAttributeName(name: String): String = when (name) {
    "strokeWidth" -> "stroke-width"
    "strokeLinecap" -> "stroke-linecap"
    "strokeLinejoin" -> "stroke-linejoin"
    "strokeDasharray" -> "stroke-dasharray"
    "strokeDashoffset" -> "stroke-dashoffset"
    "fillOpacity" -> "fill-opacity"
    "strokeOpacity" -> "stroke-opacity"
    "fillRule" -> "fill-rule"
    "clipRule" -> "clip-rule"
    else -> name
}

private fun parseSvgTransform(text: String?): SvgAffine? {
    if (text.isNullOrBlank()) return SvgAffine.Identity
    var result = SvgAffine.Identity
    var consumed = 0
    for (match in Regex("([A-Za-z]+)\\s*\\(([^)]*)\\)").findAll(text)) {
        if (text.substring(consumed, match.range.first).any { !it.isWhitespace() && it != ',' }) return null
        consumed = match.range.last + 1
        val values = svgNumberList(match.groupValues[2])
        val radians = (values.firstOrNull() ?: 0f) * Math.PI.toFloat() / 180f
        val next = when (match.groupValues[1].lowercase()) {
            "matrix" -> if (values.size == 6) SvgAffine(values[0], values[1], values[2], values[3], values[4], values[5]) else return null
            "translate" -> SvgAffine(1f, 0f, 0f, 1f, values.firstOrNull() ?: 0f, values.getOrNull(1) ?: 0f)
            "scale" -> SvgAffine(values.firstOrNull() ?: 1f, 0f, 0f, values.getOrNull(1) ?: values.firstOrNull() ?: 1f, 0f, 0f)
            "rotate" -> {
                val angle = radians
                val rotate = SvgAffine(cos(angle), sin(angle), -sin(angle), cos(angle), 0f, 0f)
                if (values.size >= 3) {
                    val cx = values[1]
                    val cy = values[2]
                    SvgAffine(1f, 0f, 0f, 1f, cx, cy).times(rotate).times(SvgAffine(1f, 0f, 0f, 1f, -cx, -cy))
                } else rotate
            }
            "skewx" -> SvgAffine(1f, 0f, tan(radians), 1f, 0f, 0f)
            "skewy" -> SvgAffine(1f, tan(radians), 0f, 1f, 0f, 0f)
            else -> return null
        }
        result = result.times(next)
    }
    if (text.substring(consumed).any { !it.isWhitespace() && it != ',' }) return null
    return result
}

private fun svgPaintColor(text: String?, currentColor: Color): Color? {
    val raw = text?.trim()?.lowercase() ?: return null
    if (raw == "none") return null
    if (raw == "currentcolor") return currentColor
    if (raw.startsWith("#")) {
        val digits = raw.substring(1)
        fun expanded(): String? = when (digits.length) {
            3, 4 -> digits.map { "$it$it" }.joinToString("")
            6, 8 -> digits
            else -> null
        }
        val hex = expanded() ?: return null
        val value = hex.toLongOrNull(16) ?: return null
        val rgb = if (hex.length == 8) value shr 8 else value
        val alpha = if (hex.length == 8) (value and 0xff).toFloat() / 255f else 1f
        return Color(
            red = ((rgb shr 16) and 0xff).toFloat() / 255f,
            green = ((rgb shr 8) and 0xff).toFloat() / 255f,
            blue = (rgb and 0xff).toFloat() / 255f,
            alpha = alpha,
        )
    }
    return when (raw) {
        "black" -> Color.Black
        "white" -> Color.White
        "red" -> Color(1f, 0f, 0f)
        "green" -> Color(0f, 0.5019608f, 0f)
        "blue" -> Color(0f, 0f, 1f)
        "yellow" -> Color(1f, 1f, 0f)
        "transparent" -> Color.Transparent
        else -> null
    }
}

class DuiSvgDocument(
    val tag: String,
    val props: Map<String, Expr>,
    val children: List<DuiNode>,
    intrinsicWidthOverride: Float? = null,
    intrinsicHeightOverride: Float? = null,
    private val currentColor: Color = Color.Black,
) {
    val intrinsicWidth: Float = intrinsicWidthOverride ?: svgNumber(props["width"]) ?: 300f
    val intrinsicHeight: Float = intrinsicHeightOverride ?: svgNumber(props["height"]) ?: 150f
    val viewBox: Rect
    val childFrames: Map<String, Rect>
    val unsupported: List<String>

    init {
        val numbers = literalScalar(props["viewBox"])?.let(::svgNumberList).orEmpty()
        viewBox = if (numbers.size == 4 && numbers[2] > 0f && numbers[3] > 0f) {
            Rect(numbers[0], numbers[1], numbers[0] + numbers[2], numbers[1] + numbers[3])
        } else Rect(0f, 0f, max(intrinsicWidth, 0.0001f), max(intrinsicHeight, 0.0001f))
        val problems = mutableListOf<String>()
        validateChildren(children, problems)
        val inherited = rootPaintState()
        val rawFrames = mutableMapOf<String, Rect>()
        measureChildren(children, inherited, SvgAffine.Identity, rawFrames)
        val scale = min(intrinsicWidth / max(viewBox.width, 0.0001f), intrinsicHeight / max(viewBox.height, 0.0001f))
        val ox = (intrinsicWidth - viewBox.width * scale) / 2f - viewBox.left * scale
        val oy = (intrinsicHeight - viewBox.height * scale) / 2f - viewBox.top * scale
        childFrames = rawFrames.mapValues { (_, rect) ->
            Rect(
                ox + rect.left * scale,
                oy + rect.top * scale,
                ox + rect.right * scale,
                oy + rect.bottom * scale,
            )
        }
        unsupported = problems.distinct().sorted()
    }

    private fun rootPaintState(): SvgPaintState {
        var state = SvgPaintState()
        literalScalar(props["fill"])?.let { state = state.copy(fill = it) }
        literalScalar(props["stroke"])?.let { state = state.copy(stroke = it) }
        svgNumber(prop(props, "strokeWidth"))?.let { state = state.copy(strokeWidth = it) }
        svgNumber(prop(props, "fillOpacity"))?.let { state = state.copy(fillOpacity = it) }
        svgNumber(prop(props, "strokeOpacity"))?.let { state = state.copy(strokeOpacity = it) }
        svgNumber(props["opacity"])?.let { state = state.copy(opacity = it) }
        return state
    }

    private fun paintState(element: DuiNode, inherited: SvgPaintState): SvgPaintState {
        var state = inherited
        literalScalar(element.props["fill"])?.let { state = state.copy(fill = it) }
        literalScalar(element.props["stroke"])?.let { state = state.copy(stroke = it) }
        svgNumber(prop(element.props, "strokeWidth"))?.let { state = state.copy(strokeWidth = it) }
        svgNumber(prop(element.props, "fillOpacity"))?.let { state = state.copy(fillOpacity = it) }
        svgNumber(prop(element.props, "strokeOpacity"))?.let { state = state.copy(strokeOpacity = it) }
        svgNumber(element.props["opacity"])?.let { state = state.copy(opacity = it) }
        literalScalar(prop(element.props, "fillRule"))?.let { state = state.copy(fillRule = it.lowercase()) }
        literalScalar(prop(element.props, "strokeLinecap"))?.let {
            state = state.copy(lineCap = when (it.lowercase()) {
                "round" -> StrokeCap.Round
                "square" -> StrokeCap.Square
                else -> StrokeCap.Butt
            })
        }
        literalScalar(prop(element.props, "strokeLinejoin"))?.let {
            state = state.copy(lineJoin = when (it.lowercase()) {
                "round" -> StrokeJoin.Round
                "bevel" -> StrokeJoin.Bevel
                else -> StrokeJoin.Miter
            })
        }
        literalScalar(prop(element.props, "strokeDasharray"))?.let {
            state = if (it.trim().lowercase() == "none") state.copy(dash = null)
            else state.copy(dash = svgNumberList(it).map { value -> max(0f, value) }.toFloatArray())
        }
        svgNumber(prop(element.props, "strokeDashoffset"))?.let { state = state.copy(dashOffset = it) }
        return state
    }

    private fun numberProp(element: DuiNode, name: String, fallback: Float = 0f): Float =
        svgNumber(element.props[name]) ?: svgNumber(element.props[svgAttributeName(name)]) ?: fallback

    private fun shapePath(element: DuiNode): Path? {
        fun num(name: String, fallback: Float = 0f) = numberProp(element, name, fallback)
        return when (element.tag?.lowercase()) {
            "rect" -> {
                val x = num("x")
                val y = num("y")
                val width = num("width")
                val height = num("height")
                if (width <= 0f || height <= 0f) return null
                var rx = num("rx", -1f)
                var ry = num("ry", -1f)
                if (rx < 0f && ry >= 0f) rx = ry
                if (ry < 0f && rx >= 0f) ry = rx
                rx = if (rx < 0f) 0f else min(rx, width / 2f)
                ry = if (ry < 0f) 0f else min(ry, height / 2f)
                Path().apply {
                    if (rx == 0f || ry == 0f) addRect(Rect(x, y, x + width, y + height))
                    else addRoundRect(androidx.compose.ui.geometry.RoundRect(Rect(x, y, x + width, y + height), androidx.compose.ui.geometry.CornerRadius(rx, ry)))
                }
            }
            "circle" -> {
                val radius = num("r")
                if (radius <= 0f) null else Path().apply { addOval(Rect(num("cx") - radius, num("cy") - radius, num("cx") + radius, num("cy") + radius)) }
            }
            "ellipse" -> {
                val rx = num("rx")
                val ry = num("ry")
                if (rx <= 0f || ry <= 0f) null else Path().apply { addOval(Rect(num("cx") - rx, num("cy") - ry, num("cx") + rx, num("cy") + ry)) }
            }
            "line" -> Path().apply {
                moveTo(num("x1"), num("y1"))
                lineTo(num("x2"), num("y2"))
            }
            "polygon", "polyline" -> {
                val numbers = literalScalar(element.props["points"])?.let(::svgNumberList).orEmpty()
                if (numbers.size < 4) null else Path().apply {
                    moveTo(numbers[0], numbers[1])
                    var index = 2
                    while (index + 1 < numbers.size) {
                        lineTo(numbers[index], numbers[index + 1])
                        index += 2
                    }
                    if (element.tag?.lowercase() == "polygon") close()
                }
            }
            "path" -> literalScalar(element.props["d"])?.let(::parseSvgPath)
            else -> null
        }
    }

    private fun validateChildren(nodes: List<DuiNode>, problems: MutableList<String>) {
        val shapeTags = setOf("path", "circle", "ellipse", "line", "polygon", "polyline", "rect")
        val structuralTags = setOf("g", "defs", "title", "desc")
        val ignoredAttributes = setOf(
            "xmlns", "class", "className", "id", "role", "aria-hidden", "aria-label", "data-dui-node",
            "fill", "stroke", "strokeWidth", "stroke-width", "opacity", "fillOpacity", "fill-opacity",
            "strokeOpacity", "stroke-opacity", "fillRule", "fill-rule", "clipRule", "clip-rule",
            "strokeLinecap", "stroke-linecap", "strokeLinejoin", "stroke-linejoin", "strokeDasharray", "stroke-dasharray",
            "strokeDashoffset", "stroke-dashoffset", "transform", "viewBox", "x", "y", "width", "height", "cx", "cy", "r", "rx", "ry",
            "x1", "y1", "x2", "y2", "points", "d",
        )
        for (node in nodes) {
            if (node.kind != "element") {
                problems.add("SVG contains a non-element child ${node.kind}")
                continue
            }
            val tag = node.tag?.lowercase().orEmpty()
            if (tag !in shapeTags && tag !in structuralTags) problems.add("SVG <$tag> is outside the bounded native vector subset")
            for ((key, value) in node.props) {
                if (literalScalar(value) == null) problems.add("SVG <$tag> attribute $key is not a literal scalar")
                else if (key !in ignoredAttributes) problems.add("SVG <$tag> attribute $key has no bounded native vector mapping")
            }
            literalScalar(node.props["transform"])?.let {
                if (parseSvgTransform(it) == null) problems.add("SVG <$tag> transform is outside the bounded affine subset")
            }
            if (tag == "path") {
                val data = literalScalar(node.props["d"])
                if (data == null || parseSvgPath(data) == null) problems.add("SVG path data could not be parsed")
            }
            validateChildren(node.children, problems)
        }
    }

    private fun measureChildren(nodes: List<DuiNode>, inherited: SvgPaintState, parentTransform: SvgAffine, frames: MutableMap<String, Rect>) {
        for (node in nodes) {
            if (node.kind != "element") continue
            val tag = node.tag?.lowercase().orEmpty()
            if (tag == "defs" || tag == "title" || tag == "desc") continue
            val state = paintState(node, inherited)
            val localTransform = parseSvgTransform(literalScalar(node.props["transform"])) ?: SvgAffine.Identity
            val transform = parentTransform.times(localTransform)
            shapePath(node)?.let { path ->
                if ((state.fill?.lowercase() != "none") || (state.stroke?.lowercase() != "none")) {
                    val copy = Path()
                    copy.addPath(path)
                    copy.transform(transform.toComposeMatrix())
                    frames[node.id] = copy.getBounds()
                }
            }
            measureChildren(node.children, state, transform, frames)
        }
    }

    fun drawInto(scope: DrawScope, drawSize: Size) {
        if (intrinsicWidth <= 0f || intrinsicHeight <= 0f || drawSize.width <= 0f || drawSize.height <= 0f) return
        val scale = min(drawSize.width / max(viewBox.width, 0.0001f), drawSize.height / max(viewBox.height, 0.0001f))
        val ox = (drawSize.width - viewBox.width * scale) / 2f - viewBox.left * scale
        val oy = (drawSize.height - viewBox.height * scale) / 2f - viewBox.top * scale
        with(scope) {
            withTransform({
                translate(ox, oy)
                scale(scale, scale, Offset.Zero)
            }) {
                drawChildren(children, rootPaintState())
            }
        }
    }

    private fun DrawScope.drawChildren(nodes: List<DuiNode>, inherited: SvgPaintState) {
        for (node in nodes) {
            if (node.kind != "element") continue
            val tag = node.tag?.lowercase().orEmpty()
            if (tag == "defs" || tag == "title" || tag == "desc") continue
            val state = paintState(node, inherited)
            val transform = parseSvgTransform(literalScalar(node.props["transform"])) ?: SvgAffine.Identity
            withTransform({
                transform(transform.toComposeMatrix())
            }) {
                shapePath(node)?.let { path ->
                    val opacity = state.opacity.coerceIn(0f, 1f)
                    if (state.fillRule == "evenodd") path.fillType = PathFillType.EvenOdd
                    svgPaintColor(state.fill, currentColor)?.let { color ->
                        drawPath(path, color.copy(alpha = color.alpha * opacity * state.fillOpacity.coerceIn(0f, 1f)))
                    }
                    svgPaintColor(state.stroke, currentColor)?.let { color ->
                        if (state.strokeWidth > 0f) {
                            drawPath(
                                path,
                                color.copy(alpha = color.alpha * opacity * state.strokeOpacity.coerceIn(0f, 1f)),
                                style = Stroke(
                                    width = state.strokeWidth,
                                    cap = state.lineCap,
                                    join = state.lineJoin,
                                    pathEffect = state.dash?.takeIf { it.isNotEmpty() }?.let { PathEffect.dashPathEffect(it, state.dashOffset) },
                                ),
                            )
                        }
                    }
                }
                drawChildren(node.children, state)
            }
        }
    }
}

@Composable
fun DuiSvgCanvas(document: DuiSvgDocument, frameStore: FrameStore?, density: Float, modifier: Modifier = Modifier) {
    Canvas(
        modifier = modifier.fillMaxSize().onGloballyPositioned { coordinates ->
            if (frameStore == null) return@onGloballyPositioned
            val actualWidth = coordinates.size.width / density
            val actualHeight = coordinates.size.height / density
            if (actualWidth <= 0f || actualHeight <= 0f || document.intrinsicWidth <= 0f || document.intrinsicHeight <= 0f) return@onGloballyPositioned
            val scaleX = actualWidth / document.intrinsicWidth
            val scaleY = actualHeight / document.intrinsicHeight
            val scale = min(scaleX, scaleY)
            val ox = (actualWidth - document.intrinsicWidth * scale) / 2f
            val oy = (actualHeight - document.intrinsicHeight * scale) / 2f
            val origin = coordinates.positionInRoot()
            for ((id, rect) in document.childFrames) {
                frameStore.update(
                    id,
                    FrameBox(
                        id,
                        origin.x / density + ox + rect.left * scale,
                        origin.y / density + oy + rect.top * scale,
                        rect.width * scale,
                        rect.height * scale,
                        0,
                    ),
                )
            }
        },
    ) {
        document.drawInto(this, size)
    }
}

private fun parseSvgPath(data: String): Path? {
    val tokens = Regex("[A-Za-z]|[+-]?(?:(?:\\d+\\.\\d*)|(?:\\.\\d+)|(?:\\d+))(?:[eE][+-]?\\d+)?")
        .findAll(data).map { it.value }.toList()
    if (tokens.isEmpty()) return null
    var index = 0
    var command = 'M'
    var x = 0f
    var y = 0f
    var startX = 0f
    var startY = 0f
    var lastCubicX: Float? = null
    var lastCubicY: Float? = null
    var lastQuadraticX: Float? = null
    var lastQuadraticY: Float? = null
    val path = Path()

    fun isCommand(token: String) = token.length == 1 && token[0].isLetter()
    fun number(): Float? {
        if (index >= tokens.size || isCommand(tokens[index])) return null
        val value = tokens[index].toFloatOrNull() ?: return null
        index += 1
        return value
    }
    fun point(relative: Boolean): Pair<Float, Float>? {
        val px = number() ?: return null
        val py = number() ?: return null
        return Pair(px + if (relative) x else 0f, py + if (relative) y else 0f)
    }
    fun clearSmooth() {
        lastCubicX = null; lastCubicY = null; lastQuadraticX = null; lastQuadraticY = null
    }

    while (index < tokens.size) {
        if (isCommand(tokens[index])) {
            command = tokens[index][0]
            index += 1
        }
        val relative = command.isLowerCase()
        when (command.uppercaseChar()) {
            'M' -> {
                val first = point(relative) ?: return if (path.isEmpty) null else path
                path.moveTo(first.first, first.second)
                x = first.first; y = first.second; startX = x; startY = y
                command = if (relative) 'l' else 'L'
                clearSmooth()
            }
            'L' -> {
                val next = point(relative) ?: return path
                path.lineTo(next.first, next.second)
                x = next.first; y = next.second
                clearSmooth()
            }
            'H' -> {
                val nx = number() ?: return path
                x = nx + if (relative) x else 0f
                path.lineTo(x, y)
                clearSmooth()
            }
            'V' -> {
                val ny = number() ?: return path
                y = ny + if (relative) y else 0f
                path.lineTo(x, y)
                clearSmooth()
            }
            'C' -> {
                val c1 = point(relative) ?: return path
                val c2 = point(relative) ?: return path
                val end = point(relative) ?: return path
                path.cubicTo(c1.first, c1.second, c2.first, c2.second, end.first, end.second)
                x = end.first; y = end.second
                lastCubicX = c2.first; lastCubicY = c2.second; lastQuadraticX = null; lastQuadraticY = null
            }
            'S' -> {
                val c2 = point(relative) ?: return path
                val end = point(relative) ?: return path
                val c1x = lastCubicX?.let { x * 2f - it } ?: x
                val c1y = lastCubicY?.let { y * 2f - it } ?: y
                path.cubicTo(c1x, c1y, c2.first, c2.second, end.first, end.second)
                x = end.first; y = end.second
                lastCubicX = c2.first; lastCubicY = c2.second; lastQuadraticX = null; lastQuadraticY = null
            }
            'Q' -> {
                val control = point(relative) ?: return path
                val end = point(relative) ?: return path
                path.quadraticBezierTo(control.first, control.second, end.first, end.second)
                x = end.first; y = end.second
                lastQuadraticX = control.first; lastQuadraticY = control.second; lastCubicX = null; lastCubicY = null
            }
            'T' -> {
                val end = point(relative) ?: return path
                val cx = lastQuadraticX?.let { x * 2f - it } ?: x
                val cy = lastQuadraticY?.let { y * 2f - it } ?: y
                path.quadraticBezierTo(cx, cy, end.first, end.second)
                x = end.first; y = end.second
                lastQuadraticX = cx; lastQuadraticY = cy; lastCubicX = null; lastCubicY = null
            }
            'A' -> {
                val rx = number() ?: return path
                val ry = number() ?: return path
                val rotation = number() ?: return path
                val largeArc = number() ?: return path
                val sweep = number() ?: return path
                val end = point(relative) ?: return path
                addSvgArc(path, x, y, end.first, end.second, abs(rx), abs(ry), rotation, largeArc != 0f, sweep != 0f)
                x = end.first; y = end.second
                clearSmooth()
            }
            'Z' -> {
                path.close()
                x = startX; y = startY
                clearSmooth()
            }
            else -> return if (path.isEmpty) null else path
        }
    }
    return if (path.isEmpty) null else path
}

private fun addSvgArc(path: Path, x0: Float, y0: Float, x1: Float, y1: Float, rxInput: Float, ryInput: Float, rotationDegrees: Float, largeArc: Boolean, sweep: Boolean) {
    if (rxInput <= 0f || ryInput <= 0f || (x0 == x1 && y0 == y1)) {
        path.lineTo(x1, y1)
        return
    }
    val phi = rotationDegrees * Math.PI.toFloat() / 180f
    val cosPhi = cos(phi)
    val sinPhi = sin(phi)
    val dx = (x0 - x1) / 2f
    val dy = (y0 - y1) / 2f
    val x1p = cosPhi * dx + sinPhi * dy
    val y1p = -sinPhi * dx + cosPhi * dy
    var rx = rxInput
    var ry = ryInput
    val lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry)
    if (lambda > 1f) {
        val scale = sqrt(lambda)
        rx *= scale
        ry *= scale
    }
    val numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
    val denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p
    val sign = if (largeArc != sweep) 1f else -1f
    val coefficient = sign * sqrt(max(0f, numerator / max(denominator, 0.0000001f)))
    val cxp = coefficient * rx * y1p / ry
    val cyp = -coefficient * ry * x1p / rx
    val cx = cosPhi * cxp - sinPhi * cyp + (x0 + x1) / 2f
    val cy = sinPhi * cxp + cosPhi * cyp + (y0 + y1) / 2f

    fun angle(ux: Float, uy: Float, vx: Float, vy: Float): Float {
        val dot = ux * vx + uy * vy
        val length = max(hypot(ux, uy) * hypot(vx, vy), 0.0000001f)
        var result = acos((dot / length).coerceIn(-1f, 1f))
        if (ux * vy - uy * vx < 0f) result = -result
        return result
    }

    val theta1 = angle(1f, 0f, (x1p - cxp) / rx, (y1p - cyp) / ry)
    var delta = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
    val twoPi = Math.PI.toFloat() * 2f
    if (sweep && delta < 0f) delta += twoPi
    if (!sweep && delta > 0f) delta -= twoPi
    val segments = max(1, ceil(abs(delta) / (Math.PI.toFloat() / 2f)).toInt())
    val step = delta / segments

    fun ellipsePoint(theta: Float): Pair<Float, Float> {
        val ex = rx * cos(theta)
        val ey = ry * sin(theta)
        return Pair(cx + cosPhi * ex - sinPhi * ey, cy + sinPhi * ex + cosPhi * ey)
    }
    fun ellipseDerivative(theta: Float): Pair<Float, Float> {
        val ex = -rx * sin(theta)
        val ey = ry * cos(theta)
        return Pair(cosPhi * ex - sinPhi * ey, sinPhi * ex + cosPhi * ey)
    }
    for (segment in 0 until segments) {
        val t1 = theta1 + step * segment
        val t2 = t1 + step
        val alpha = 4f / 3f * tan((t2 - t1) / 4f)
        val p1 = ellipsePoint(t1)
        val p2 = ellipsePoint(t2)
        val d1 = ellipseDerivative(t1)
        val d2 = ellipseDerivative(t2)
        path.cubicTo(
            p1.first + alpha * d1.first,
            p1.second + alpha * d1.second,
            p2.first - alpha * d2.first,
            p2.second - alpha * d2.second,
            p2.first,
            p2.second,
        )
    }
}
