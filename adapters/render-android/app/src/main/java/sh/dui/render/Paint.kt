package sh.dui.render

import androidx.compose.foundation.background
import androidx.compose.foundation.layout.padding
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawBehind
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.RoundRect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import kotlin.math.min

data class CornerRadii(var topLeft: Float = 0f, var topRight: Float = 0f, var bottomRight: Float = 0f, var bottomLeft: Float = 0f)
data class BorderEdge(val width: Float, val color: Color, val style: String)
data class BorderEdges(val top: BorderEdge? = null, val right: BorderEdge? = null, val bottom: BorderEdge? = null, val left: BorderEdge? = null) {
    val isEmpty get() = top == null && right == null && bottom == null && left == null
}
data class BoxVisual(
    val fill: Color? = null,
    val radii: CornerRadii = CornerRadii(),
    val borders: BorderEdges = BorderEdges(),
    val dotColor: Color? = null,
    val dotRadius: Float = 1f,
    val tileWidth: Float = 8f,
    val tileHeight: Float = 8f,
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

fun Modifier.duiBoxPaint(visual: BoxVisual): Modifier = drawBehind {
    if (size.width <= 0f || size.height <= 0f) return@drawBehind
    val path = roundedPath(size.width, size.height, visual.radii)
    visual.fill?.let { drawPath(path, it) }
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
    fun stroke(edge: BorderEdge): Stroke = when (edge.style) {
        "dashed" -> Stroke(width = edge.width, pathEffect = PathEffect.dashPathEffect(floatArrayOf(edge.width * 3f, edge.width * 2f)))
        "dotted" -> Stroke(width = edge.width, pathEffect = PathEffect.dashPathEffect(floatArrayOf(0.1f, edge.width * 1.7f)))
        else -> Stroke(width = edge.width)
    }
    visual.borders.top?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(0f, edge.width / 6f), Offset(size.width, edge.width / 6f), edge.width / 3f)
            drawLine(edge.color, Offset(0f, edge.width * 5f / 6f), Offset(size.width, edge.width * 5f / 6f), edge.width / 3f)
        } else drawLine(edge.color, Offset(0f, edge.width / 2f), Offset(size.width, edge.width / 2f), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    visual.borders.bottom?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(0f, size.height - edge.width / 6f), Offset(size.width, size.height - edge.width / 6f), edge.width / 3f)
            drawLine(edge.color, Offset(0f, size.height - edge.width * 5f / 6f), Offset(size.width, size.height - edge.width * 5f / 6f), edge.width / 3f)
        } else drawLine(edge.color, Offset(0f, size.height - edge.width / 2f), Offset(size.width, size.height - edge.width / 2f), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    visual.borders.left?.let { edge ->
        if (edge.style == "double") {
            drawLine(edge.color, Offset(edge.width / 6f, 0f), Offset(edge.width / 6f, size.height), edge.width / 3f)
            drawLine(edge.color, Offset(edge.width * 5f / 6f, 0f), Offset(edge.width * 5f / 6f, size.height), edge.width / 3f)
        } else drawLine(edge.color, Offset(edge.width / 2f, 0f), Offset(edge.width / 2f, size.height), edge.width, pathEffect = stroke(edge).pathEffect)
    }
    visual.borders.right?.let { edge ->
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
        size = androidx.compose.ui.geometry.Size(size.width - 1f, size.height - 1f),
        style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2f))),
    )
}

@Composable
fun PlaceholderBox(reason: String, modifier: Modifier = Modifier) {
    Text(
        reason,
        modifier = modifier
            .background(Color(0xfff5f5f5))
            .padding(horizontal = 4.dp, vertical = 1.dp)
            .drawBehind {
                drawRect(
                    color = Color(0xff737373),
                    topLeft = Offset(0.5f, 0.5f),
                    size = androidx.compose.ui.geometry.Size(size.width - 1f, size.height - 1f),
                    style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(3f, 2f))),
                )
            },
        color = Color(0xff404040),
        fontSize = 11.sp,
        fontFamily = FontFamily.Monospace,
        lineHeight = 13.sp,
        softWrap = true,
    )
}

@Composable
fun UnresolvedBadge(count: Int, details: String, modifier: Modifier = Modifier) {
    Text(
        "!$count",
        modifier = modifier
            .background(Color(0xfffff7ed))
            .padding(horizontal = 2.dp)
            .drawBehind {
                drawRect(
                    color = Color(0xffd97706),
                    topLeft = Offset(0.5f, 0.5f),
                    size = androidx.compose.ui.geometry.Size(size.width - 1f, size.height - 1f),
                    style = Stroke(width = 1f, pathEffect = PathEffect.dashPathEffect(floatArrayOf(2f, 1f))),
                )
            },
        color = Color(0xff9a3412),
        fontSize = 9.sp,
        fontFamily = FontFamily.Monospace,
        lineHeight = 14.sp,
        maxLines = 1,
    )
}
