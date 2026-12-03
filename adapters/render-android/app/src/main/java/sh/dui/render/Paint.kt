package sh.dui.render

import android.graphics.LinearGradient
import android.graphics.Matrix as AndroidMatrix
import android.graphics.RadialGradient
import android.graphics.Shader
import android.graphics.SweepGradient
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Brush
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.ShaderBrush
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipPath
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.translate
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextOverflow
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.cos
import kotlin.math.floor
import kotlin.math.max
import kotlin.math.min
import kotlin.math.sin

data class CornerRadii(var topLeft: Float = 0f, var topRight: Float = 0f, var bottomRight: Float = 0f, var bottomLeft: Float = 0f)
data class BorderEdge(val width: Float, val color: Color, val style: String)
data class BorderEdges(val top: BorderEdge? = null, val right: BorderEdge? = null, val bottom: BorderEdge? = null, val left: BorderEdge? = null) {
    val isEmpty get() = top == null && right == null && bottom == null && left == null
}
data class BoxInsets(val top: Float = 0f, val right: Float = 0f, val bottom: Float = 0f, val left: Float = 0f)
data class BoxVisual(
    val fill: Color? = null,
    val radii: CornerRadii = CornerRadii(),
    val borders: BorderEdges = BorderEdges(),
    val dotColor: Color? = null,
    val dotRadius: Float = 1f,
    val tileWidth: Float = 8f,
    val tileHeight: Float = 8f,
    val fillLayers: FillLayersValue? = null,
    val padding: BoxInsets = BoxInsets(),
)

private fun roundedPath(width: Float, height: Float, radii: CornerRadii): Path {
    val limit = min(width, height) / 2f
    val tl = min(radii.topLeft, limit).coerceAtLeast(0f)
    val tr = min(radii.topRight, limit).coerceAtLeast(0f)
    val br = min(radii.bottomRight, limit).coerceAtLeast(0f)
    val bl = min(radii.bottomLeft, limit).coerceAtLeast(0f)
    return Path().apply {
        addRoundRect(RoundRect(Rect(0f, 0f, width, height), CornerRadius(tl), CornerRadius(tr), CornerRadius(br), CornerRadius(bl)))
    }
}

private fun androidColor(value: String): Int? {
    val color = duiColor(value) ?: return null
    val alpha = (color.alpha * 255f).toInt().coerceIn(0, 255)
    val red = (color.red * 255f).toInt().coerceIn(0, 255)
    val green = (color.green * 255f).toInt().coerceIn(0, 255)
    val blue = (color.blue * 255f).toInt().coerceIn(0, 255)
    return (alpha shl 24) or (red shl 16) or (green shl 8) or blue
}

private fun supportedFillLength(length: LengthValue): Boolean = length.unit in setOf("px", "dp", "pt", "percent")

fun fillLayerUnsupportedReason(layer: FillLayer): String? {
    when (val paint = layer.paint) {
        is FillPaint.Solid -> if (duiColor(paint.color) == null) return "solid fill has an invalid color"
        is FillPaint.LinearGradient -> {
            if (paint.repeating) return "repeating linear gradients are not representable by one Compose brush"
            if (paint.stops.size < 2) return "linear gradient has fewer than two color stops"
            if (paint.stops.any { duiColor(it.color) == null }) return "linear gradient has an invalid color stop"
            if (paint.stops.any { (it.start != null && !supportedFillLength(it.start)) || (it.end != null && !supportedFillLength(it.end)) }) {
                return "linear gradient stop positions use units outside the bounded px/pt/percent subset"
            }
        }
        is FillPaint.RadialGradient -> {
            if (paint.repeating) return "repeating radial gradients are not representable by one Compose shader"
            if (paint.stops.size < 2) return "radial gradient has fewer than two color stops"
            if (paint.stops.any { duiColor(it.color) == null }) return "radial gradient has an invalid color stop"
            if (paint.stops.any { (it.start != null && !supportedFillLength(it.start)) || (it.end != null && !supportedFillLength(it.end)) }) {
                return "radial gradient stop positions use units outside the bounded px/pt/percent subset"
            }
            val centeredEllipse = paint.shape == "ellipse" && paint.extent == "farthestCorner" &&
                paint.center.x.alignment == 0.5f && paint.center.y.alignment == 0.5f &&
                paint.center.x.offset == null && paint.center.y.offset == null
            if (paint.shape != "circle" && !centeredEllipse) {
                return "Compose exposes circular radial shaders; this ellipse center/extent combination is outside the bounded native subset"
            }
        }
        is FillPaint.ConicGradient -> {
            if (paint.repeating) return "repeating conic gradients are not representable by one Compose shader"
            if (paint.stops.size < 2) return "conic gradient has fewer than two color stops"
            if (paint.stops.any { duiColor(it.color) == null }) return "conic gradient has an invalid color stop"
            // Length grammar does not carry CSS angles. Percent stops are exact; absolute lengths are not angles.
            if (paint.stops.any { (it.start != null && it.start?.unit != "percent") || (it.end != null && it.end?.unit != "percent") }) {
                return "conic gradient stop positions must be percentages in the bounded native subset"
            }
        }
        is FillPaint.Image -> return "${paint.referenceKind} image fill ${paint.referenceText} is unavailable to the offline expanded-model renderer"
        is FillPaint.Unsupported -> return "unknown fill paint kind ${paint.kind}"
    }
    layer.repeat?.let {
        if (it.x in setOf("space", "round") || it.y in setOf("space", "round")) {
            return "space and round background repeat modes have no exact Compose tile mode"
        }
        if (it.x !in setOf("repeat", "noRepeat") || it.y !in setOf("repeat", "noRepeat")) return "unknown background repeat mode"
    }
    layer.size?.let { size ->
        if (size.kind in setOf("cover", "contain")) return "cover/contain sizing has no intrinsic gradient or missing-image ratio in the bounded Compose subset"
        if (size.kind !in setOf("auto", "explicit")) return "unknown fill layer size kind ${size.kind}"
        if ((size.width != null && !supportedFillLength(size.width)) || (size.height != null && !supportedFillLength(size.height))) {
            return "fill layer sizes use units outside the bounded px/pt/percent subset"
        }
    }
    layer.position?.let { position ->
        for (axis in listOf(position.x, position.y)) {
            axis.offset?.let { if (!supportedFillLength(it)) return "fill layer position offsets use units outside the bounded px/pt/percent subset" }
        }
    }
    if (layer.clip != null && layer.clip !in setOf("borderBox", "paddingBox", "contentBox")) return "unknown fill layer clip box ${layer.clip}"
    if (layer.origin != null && layer.origin !in setOf("borderBox", "paddingBox", "contentBox")) return "unknown fill layer origin box ${layer.origin}"
    return null
}

private fun fillLength(length: LengthValue?, horizontal: Boolean, width: Float, height: Float): Float? {
    if (length == null) return null
    return when (length.unit) {
        "px", "dp" -> length.value
        "pt" -> length.value * 96f / 72f
        "percent" -> length.value * (if (horizontal) width else height) / 100f
        else -> null
    }
}

private data class FillRect(val left: Float, val top: Float, val right: Float, val bottom: Float) {
    val width get() = right - left
    val height get() = bottom - top
}

private fun insetRect(rect: FillRect, left: Float, top: Float, right: Float, bottom: Float) = FillRect(
    rect.left + left,
    rect.top + top,
    rect.right - right,
    rect.bottom - bottom,
)

private fun fillBox(rect: FillRect, visual: BoxVisual, box: String?): FillRect {
    val border = BoxInsets(
        top = visual.borders.top?.width ?: 0f,
        right = visual.borders.right?.width ?: 0f,
        bottom = visual.borders.bottom?.width ?: 0f,
        left = visual.borders.left?.width ?: 0f,
    )
    return when (box) {
        "paddingBox" -> insetRect(rect, border.left, border.top, border.right, border.bottom)
        "contentBox" -> insetRect(
            rect,
            border.left + visual.padding.left,
            border.top + visual.padding.top,
            border.right + visual.padding.right,
            border.bottom + visual.padding.bottom,
        )
        else -> rect
    }
}

private fun stopEntries(stops: List<FillStop>, gradientLength: Float): Pair<IntArray, FloatArray?>? {
    if (stops.size < 2) return null
    val colors = stops.map { androidColor(it.color) ?: return null }
    if (stops.all { it.start == null && it.end == null }) return colors.toIntArray() to null
    if (stops.any { it.start == null }) return null
    val expandedColors = mutableListOf<Int>()
    val positions = mutableListOf<Float>()
    fun position(length: LengthValue): Float? = when (length.unit) {
        "percent" -> length.value / 100f
        "px", "dp" -> if (gradientLength > 0f) length.value / gradientLength else null
        "pt" -> if (gradientLength > 0f) length.value * 96f / 72f / gradientLength else null
        else -> null
    }
    for ((index, stop) in stops.withIndex()) {
        val fallback = index.toFloat() / (stops.size - 1).coerceAtLeast(1)
        val start = stop.start?.let { position(it) } ?: fallback
        val end = stop.end?.let { position(it) } ?: start
        expandedColors.add(colors[index])
        positions.add(start.coerceIn(0f, 1f))
        if (stop.end != null && abs(end - start) > 0.0001f) {
            expandedColors.add(colors[index])
            positions.add(end.coerceIn(0f, 1f))
        }
    }
    val ordered = expandedColors.zip(positions).sortedBy { it.second }
    return ordered.map { it.first }.toIntArray() to ordered.map { it.second }.toFloatArray()
}

private class FillShaderBrush(private val factory: (Size) -> Shader) : ShaderBrush() {
    override fun createShader(size: Size): Shader = factory(size)
}

private fun linearShader(paint: FillPaint.LinearGradient, tileSize: Size): Shader {
    val theta = Math.toRadians(paint.angle.toDouble())
    val dx = sin(theta).toFloat()
    val dy = -cos(theta).toFloat()
    val halfLength = (abs(tileSize.width * dx) + abs(tileSize.height * dy)) / 2f
    val cx = tileSize.width / 2f
    val cy = tileSize.height / 2f
    val length = (halfLength * 2f).coerceAtLeast(0.0001f)
    val normalized = stopEntries(paint.stops, length) ?: stopEntries(paint.stops, 1f)!!
    return LinearGradient(
        cx - dx * halfLength,
        cy - dy * halfLength,
        cx + dx * halfLength,
        cy + dy * halfLength,
        normalized.first,
        normalized.second,
        Shader.TileMode.CLAMP,
    )
}

private fun centerOffset(axis: FillAxisPosition, horizontal: Boolean, width: Float, height: Float): Float {
    val base = axis.alignment * (if (horizontal) width else height)
    return base + (fillLength(axis.offset, horizontal, width, height) ?: 0f)
}

private fun radialShader(paint: FillPaint.RadialGradient, tileSize: Size): Shader {
    val cx = centerOffset(paint.center.x, true, tileSize.width, tileSize.height)
    val cy = centerOffset(paint.center.y, false, tileSize.width, tileSize.height)
    fun distanceCorner(signX: Float, signY: Float): Pair<Float, Float> {
        val x = if (signX < 0f) cx else tileSize.width - cx
        val y = if (signY < 0f) cy else tileSize.height - cy
        return x to y
    }
    val radius: Float
    var scaleX = 1f
    if (paint.shape == "ellipse") {
        val rx = tileSize.width / 2f
        val ry = tileSize.height / 2f
        radius = ry.coerceAtLeast(0.0001f)
        scaleX = if (ry > 0f) rx / ry else 1f
    } else {
        val horizontalNear = min(cx, tileSize.width - cx)
        val verticalNear = min(cy, tileSize.height - cy)
        val horizontalFar = max(cx, tileSize.width - cx)
        val verticalFar = max(cy, tileSize.height - cy)
        radius = when (paint.extent) {
            "closestSide" -> min(horizontalNear, verticalNear)
            "farthestSide" -> max(horizontalFar, verticalFar)
            "closestCorner" -> listOf(
                distanceCorner(-1f, -1f), distanceCorner(1f, -1f), distanceCorner(-1f, 1f), distanceCorner(1f, 1f),
            ).minOf { (x, y) -> kotlin.math.hypot(x, y) }
            else -> listOf(
                distanceCorner(-1f, -1f), distanceCorner(1f, -1f), distanceCorner(-1f, 1f), distanceCorner(1f, 1f),
            ).maxOf { (x, y) -> kotlin.math.hypot(x, y) }
        }.coerceAtLeast(0.0001f)
    }
    val entries = stopEntries(paint.stops, radius) ?: stopEntries(paint.stops, 1f)!!
    val shader = RadialGradient(cx, cy, radius, entries.first, entries.second, Shader.TileMode.CLAMP)
    if (scaleX != 1f) {
        val matrix = AndroidMatrix()
        matrix.setScale(scaleX, 1f, cx, cy)
        shader.setLocalMatrix(matrix)
    }
    return shader
}

private fun conicShader(paint: FillPaint.ConicGradient, tileSize: Size): Shader {
    val cx = centerOffset(paint.center.x, true, tileSize.width, tileSize.height)
    val cy = centerOffset(paint.center.y, false, tileSize.width, tileSize.height)
    val entries = stopEntries(paint.stops, 1f)!!
    val shader = SweepGradient(cx, cy, entries.first, entries.second)
    val matrix = AndroidMatrix()
    matrix.setRotate(paint.fromAngle - 90f, cx, cy)
    shader.setLocalMatrix(matrix)
    return shader
}

private fun fixedSizeBrush(paint: FillPaint, width: Float, height: Float): Brush? {
    val tileSize = Size(width, height)
    val shader = when (paint) {
        is FillPaint.LinearGradient -> linearShader(paint, tileSize)
        is FillPaint.RadialGradient -> radialShader(paint, tileSize)
        is FillPaint.ConicGradient -> conicShader(paint, tileSize)
        else -> return null
    }
    return FillShaderBrush { shader }
}

private fun axisPositions(first: Float, tile: Float, clipMin: Float, clipMax: Float, repeat: Boolean): List<Float> {
    if (tile <= 0f || clipMax <= clipMin) return emptyList()
    val result = mutableListOf<Float>()
    if (!repeat) {
        if (first + tile > clipMin && first < clipMax) result.add(first)
        return result
    }
    var start = first
    if (start > clipMin) {
        val count = ceil((start - clipMin) / tile).coerceAtLeast(0f)
        start -= count * tile
    }
    var cursor = start
    var guard = 0
    while (cursor < clipMax && guard < 256) {
        if (cursor + tile > clipMin) result.add(cursor)
        cursor += tile
        guard += 1
    }
    return result
}

private fun DrawScope.drawFillLayer(layer: FillLayer, visual: BoxVisual) {
    val borderBox = FillRect(0f, 0f, size.width, size.height)
    val origin = fillBox(borderBox, visual, layer.origin ?: "paddingBox")
    val clip = fillBox(borderBox, visual, layer.clip ?: "borderBox")
    if (origin.width <= 0f || origin.height <= 0f || clip.width <= 0f || clip.height <= 0f) return
    val explicitWidth = fillLength(layer.size?.width, true, origin.width, origin.height)
    val explicitHeight = fillLength(layer.size?.height, false, origin.width, origin.height)
    val tileWidth = explicitWidth ?: if (layer.size == null || layer.size.kind == "auto" || layer.size.kind == "explicit") origin.width else return
    val tileHeight = explicitHeight ?: if (layer.size == null || layer.size.kind == "auto" || layer.size.kind == "explicit") origin.height else return
    if (tileWidth <= 0f || tileHeight <= 0f) return
    val position = layer.position ?: FillPosition(FillAxisPosition(0f), FillAxisPosition(0f))
    val offsetX = fillLength(position.x.offset, true, origin.width, origin.height) ?: 0f
    val offsetY = fillLength(position.y.offset, false, origin.width, origin.height) ?: 0f
    val firstX = origin.left + position.x.alignment * (origin.width - tileWidth) + offsetX
    val firstY = origin.top + position.y.alignment * (origin.height - tileHeight) + offsetY
    val repeat = layer.repeat ?: FillRepeat("repeat", "repeat")
    val xs = axisPositions(firstX, tileWidth, clip.left, clip.right, repeat.x == "repeat")
    val ys = axisPositions(firstY, tileHeight, clip.top, clip.bottom, repeat.y == "repeat")
    clipRect(clip.left, clip.top, clip.right, clip.bottom) {
        for (x in xs) {
            for (y in ys) {
                translate(x, y) {
                    when (val paint = layer.paint) {
                        is FillPaint.Solid -> duiColor(paint.color)?.let {
                            drawRect(it, size = Size(tileWidth, tileHeight))
                        }
                        else -> fixedSizeBrush(paint, tileWidth, tileHeight)?.let {
                            drawRect(it, size = Size(tileWidth, tileHeight))
                        }
                    }
                }
            }
        }
    }
}

fun Modifier.duiBoxPaint(visual: BoxVisual): Modifier = drawBehind {
    if (size.width <= 0f || size.height <= 0f) return@drawBehind
    val path = roundedPath(size.width, size.height, visual.radii)
    visual.fill?.let { drawPath(path, it) }
    visual.fillLayers?.let { fillLayers ->
        clipPath(path) {
            for (layer in fillLayers.layers) drawFillLayer(layer, visual)
        }
    }
    if (visual.fillLayers == null) {
        visual.dotColor?.let { color ->
            if (visual.tileWidth > 0f && visual.tileHeight > 0f && visual.dotRadius > 0f) {
                var y = visual.tileHeight / 2f
                while (y < size.height) {
                    var x = visual.tileWidth / 2f
                    while (x < size.width) {
                        drawCircle(color, radius = visual.dotRadius, center = Offset(x, y))
                        x += visual.tileWidth
                    }
                    y += visual.tileHeight
                }
            }
        }
    }
    fun stroke(edge: BorderEdge): Stroke = when (edge.style) {
        "dashed" -> Stroke(width = edge.width, pathEffect = PathEffect.dashPathEffect(floatArrayOf(edge.width * 3f, edge.width * 2f)))
        "dotted" -> Stroke(width = edge.width, pathEffect = PathEffect.dashPathEffect(floatArrayOf(0.1f, edge.width * 1.7f)))
        else -> Stroke(width = edge.width)
    }
    val uniformEdges = listOfNotNull(visual.borders.top, visual.borders.right, visual.borders.bottom, visual.borders.left)
    val uniformEdge = uniformEdges.firstOrNull()?.takeIf { edge ->
        uniformEdges.size == 4 && uniformEdges.all { it.width == edge.width && it.color == edge.color && it.style == edge.style } &&
            edge.style != "double" && visual.radii.topLeft == visual.radii.topRight &&
            visual.radii.topLeft == visual.radii.bottomRight && visual.radii.topLeft == visual.radii.bottomLeft &&
            visual.radii.topLeft > 0f
    }
    if (uniformEdge != null) {
        val inset = uniformEdge.width / 2f
        val innerWidth = size.width - uniformEdge.width
        val innerHeight = size.height - uniformEdge.width
        val outerRadius = min(visual.radii.topLeft, min(size.width, size.height) / 2f)
        val strokeRadius = (outerRadius - inset).coerceIn(0f, min(innerWidth, innerHeight) / 2f)
        drawRoundRect(
            color = uniformEdge.color,
            topLeft = Offset(inset, inset),
            size = Size(innerWidth, innerHeight),
            cornerRadius = CornerRadius(strokeRadius, strokeRadius),
            style = stroke(uniformEdge),
        )
    } else visual.borders.top?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(0f, edge.width / 6f), Offset(size.width, edge.width / 6f), edge.width / 3f)
            drawLine(edge.color, Offset(0f, edge.width * 5f / 6f), Offset(size.width, edge.width * 5f / 6f), edge.width / 3f)
        } else drawLine(edge.color, Offset(0f, edge.width / 2f), Offset(size.width, edge.width / 2f), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    if (uniformEdge == null) visual.borders.bottom?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(0f, size.height - edge.width / 6f), Offset(size.width, size.height - edge.width / 6f), edge.width / 3f)
            drawLine(edge.color, Offset(0f, size.height - edge.width * 5f / 6f), Offset(size.width, size.height - edge.width * 5f / 6f), edge.width / 3f)
        } else drawLine(edge.color, Offset(0f, size.height - edge.width / 2f), Offset(size.width, size.height - edge.width / 2f), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    if (uniformEdge == null) visual.borders.left?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(edge.width / 6f, 0f), Offset(edge.width / 6f, size.height), edge.width / 3f)
            drawLine(edge.color, Offset(edge.width * 5f / 6f, 0f), Offset(edge.width * 5f / 6f, size.height), edge.width / 3f)
        } else drawLine(edge.color, Offset(edge.width / 2f, 0f), Offset(edge.width / 2f, size.height), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    if (uniformEdge == null) visual.borders.right?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(size.width - edge.width / 6f, 0f), Offset(size.width - edge.width / 6f, size.height), edge.width / 3f)
            drawLine(edge.color, Offset(size.width - edge.width * 5f / 6f, 0f), Offset(size.width - edge.width * 5f / 6f, size.height), edge.width / 3f)
        } else drawLine(edge.color, Offset(size.width - edge.width / 2f, 0f), Offset(size.width - edge.width / 2f, size.height), edge.width, pathEffect = stroke(edge).pathEffect)
    }
}

fun Modifier.duiDashedIssueOutline(): Modifier = drawBehind {
    if (size.width <= 0f || size.height <= 0f) return@drawBehind
    drawRect(
        color = Color(0xffd97706),
        topLeft = Offset(0.5f, 0.5f),
        size = Size(size.width - 1f, size.height - 1f),
        style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2f))),
    )
}

private fun Modifier.placeholderPaint(dark: Boolean): Modifier = drawBehind {
    val fill = if (dark) Color(0xff242424) else Color(0xfff5f5f5)
    val border = if (dark) Color(0xff707070) else Color(0xff737373)
    val hatch = if (dark) Color(0x0effffff) else Color(0x0b000000)
    drawRoundRect(fill, cornerRadius = CornerRadius(3f, 3f))
    val spacing = 6f
    clipPath(roundedPath(size.width, size.height, CornerRadii(3f, 3f, 3f, 3f))) {
        var x = -size.height
        while (x < size.width) {
            drawLine(hatch, Offset(x, size.height), Offset(x + size.height, 0f), strokeWidth = 1f)
            x += spacing
        }
    }
    drawRoundRect(
        color = border,
        topLeft = Offset(0.5f, 0.5f),
        size = Size(size.width - 1f, size.height - 1f),
        cornerRadius = CornerRadius(3f, 3f),
        style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2f))),
    )
}

@Composable
fun PlaceholderBox(
    reason: String,
    subject: String = "placeholder",
    dark: Boolean = false,
    reserveBadgeEnd: Boolean = false,
    centerLabel: Boolean = false,
    modifier: Modifier = Modifier,
) {
    val ink = if (dark) Color(0xffd4d4d4) else Color(0xff525252)
    val label = subject.ifEmpty { "placeholder" }
    Box(
        modifier = modifier
            .semantics { contentDescription = "Unknown placeholder: $label. $reason" }
            .placeholderPaint(dark),
    ) {
        Text(
            reason,
            modifier = Modifier.padding(horizontal = 4.dp, vertical = 2.dp),
            color = Color.Transparent,
            fontSize = 11.sp,
            fontFamily = FontFamily.Monospace,
            lineHeight = 15.4.sp,
            softWrap = true,
        )
        Row(
            modifier = Modifier
                .matchParentSize()
                .padding(start = 4.dp, end = if (reserveBadgeEnd) 16.dp else 4.dp, top = 1.dp, bottom = 1.dp),
            verticalAlignment = Alignment.CenterVertically,
            horizontalArrangement = if (centerLabel) androidx.compose.foundation.layout.Arrangement.Center else androidx.compose.foundation.layout.Arrangement.Start,
        ) {
            Box(
                modifier = Modifier
                    .size(12.dp)
                    .drawBehind {
                        drawCircle(
                            color = ink.copy(alpha = 0.82f),
                            radius = size.minDimension / 2f - 0.5f,
                            style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(2f, 1.5f))),
                        )
                    },
                contentAlignment = Alignment.Center,
            ) {
                Text("?", color = ink.copy(alpha = 0.82f), fontSize = 9.sp, lineHeight = 9.sp, fontFamily = FontFamily.Monospace)
            }
            Text(
                label,
                modifier = Modifier.padding(start = 3.dp),
                color = ink,
                fontSize = 11.sp,
                fontFamily = FontFamily.Monospace,
                lineHeight = 13.sp,
                maxLines = 1,
                overflow = TextOverflow.Ellipsis,
                softWrap = false,
            )
        }
    }
}

@Composable
fun UnresolvedBadge(count: Int, details: String, modifier: Modifier = Modifier) {
    Text(
        "!$count",
        modifier = modifier
            .drawBehind {
                drawRect(Color(0xfffff7ed))
                drawRect(
                    color = Color(0xffd97706),
                    topLeft = Offset(0.5f, 0.5f),
                    size = Size(size.width - 1f, size.height - 1f),
                    style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(2f, 1f))),
                )
            }
            .padding(horizontal = 2.dp),
        color = Color(0xff9a3412),
        fontSize = 9.sp,
        fontFamily = FontFamily.Monospace,
        lineHeight = 14.sp,
        maxLines = 1,
        textAlign = TextAlign.Center,
    )
}
