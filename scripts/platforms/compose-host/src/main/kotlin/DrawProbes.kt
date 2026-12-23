// Measures what Compose's drawing API does where its documentation gives no numbers, for the
// drawing converters (docs/en/source-model.md, Drawings): the spread of a blur or shadow radius
// as the alpha across a straight edge, the YUV color matrices, and the pixels of rounded and
// stamped lines. Everything is drawn at one pixel a dp. `java … DrawProbesKt out.json`,
// with a folder after it for the pictures of the mesh gradients.
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.shape.GenericShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.runtime.Composable
import androidx.compose.ui.ExperimentalComposeUiApi
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.dropShadow
import androidx.compose.ui.draw.innerShadow
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.BlurEffect
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ColorMatrix
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.PathEffect
import androidx.compose.ui.graphics.RectangleShape
import androidx.compose.ui.graphics.RenderEffect
import androidx.compose.ui.graphics.StampedPathEffectStyle
import androidx.compose.ui.graphics.TileMode
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.graphicsLayer
import androidx.compose.ui.graphics.shadow.Shadow
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.DpOffset
import androidx.compose.ui.unit.dp
import org.jetbrains.skia.Bitmap
import java.io.File

/** The side of a probe's picture, and where its straight edge stands. */
private const val SIDE = 160
private const val EDGE = 80
private val radii = listOf(1, 2, 4, 8, 12, 16, 24)

@OptIn(ExperimentalComposeUiApi::class)
private fun pixels(content: @Composable () -> Unit): Bitmap {
    val scene = ImageComposeScene(SIDE, SIDE, Density(1f), content = content)
    val bitmap = Bitmap.makeFromImage(scene.render())
    scene.close()
    return bitmap
}

private fun alphas(bitmap: Bitmap): List<Int> = List(SIDE) { bitmap.getColor(it, SIDE / 2) ushr 24 }

/** A box over the left half of the picture; its other edges are too far away to matter. */
private val half = Modifier.offset((-EDGE).dp, 0.dp).size((2 * EDGE).dp, SIDE.dp)

private fun blurred(effect: RenderEffect): List<Int> = alphas(
    pixels {
        Canvas(Modifier.fillMaxSize().graphicsLayer { renderEffect = effect }) {
            drawRect(Color.Black, Offset(-SIDE.toFloat(), -SIDE.toFloat()), Size((SIDE + EDGE).toFloat(), 3f * SIDE))
        }
    },
)

private fun edges(): Map<String, Any> = mapOf(
    "blurEffect" to radii.associate {
        "$it" to blurred(BlurEffect(it.toFloat(), it.toFloat(), TileMode.Decal))
    },
    "dropShadow" to radii.associate {
        val shadow = Shadow(radius = it.dp, color = Color.Black, spread = 0.dp, offset = DpOffset.Zero)
        "$it" to alphas(pixels { Box(half.dropShadow(RectangleShape, shadow)) })
    },
    "innerShadow" to radii.associate {
        val shadow = Shadow(radius = it.dp, color = Color.Black, spread = 0.dp, offset = DpOffset.Zero)
        "$it" to alphas(pixels { Box(half.innerShadow(RectangleShape, shadow)) })
    },
    // A layer over 40..120 filled up to 80 and blurred by 8, continued past its edges in each way.
    "blurTile" to mapOf(
        "clamp" to TileMode.Clamp, "repeated" to TileMode.Repeated,
        "mirror" to TileMode.Mirror, "decal" to TileMode.Decal,
    ).mapValues { (_, mode) ->
        alphas(
            pixels {
                Canvas(
                    Modifier.offset(40.dp, 40.dp).size(80.dp, 80.dp)
                        .graphicsLayer { renderEffect = BlurEffect(8f, 8f, mode) },
                ) { drawRect(Color.Black, size = Size(40f, 80f)) }
            },
        )
    },
    // How spread and offset move the edges: the shadow of 40..120 with a spread of 6, moved by 5.
    "placedDropShadow" to alphas(pixels { placed { dropShadow(RectangleShape, it) } }),
    "placedInnerShadow" to alphas(pixels { placed { innerShadow(RectangleShape, it) } }),
)

/** The hard shadows of a box with round corners of 20 and of a triangle, with the same spread. */
private fun shapes(): Map<String, Any> {
    val triangle = GenericShape { size, _ ->
        moveTo(0f, 0f)
        lineTo(size.width, 0f)
        lineTo(0f, size.height)
        close()
    }
    return mapOf("rounded" to RoundedCornerShape(20.dp), "triangle" to triangle).flatMap { (name, shape) ->
        listOf(
            "drop-$name" to rows(pixels { placed { dropShadow(shape, it) } }),
            "inner-$name" to rows(pixels { placed { innerShadow(shape, it) } }),
        )
    }.toMap()
}

@Composable
private fun placed(shadow: Modifier.(Shadow) -> Modifier) {
    val hard = Shadow(radius = 0.dp, color = Color.Black, spread = 6.dp, offset = DpOffset(5.dp, 0.dp))
    Box(Modifier.offset(40.dp, 40.dp).size(80.dp, 80.dp).shadow(hard))
}

private fun matrices(): Map<String, Any> = mapOf(
    "convertRgbToYuv" to ColorMatrix().apply { convertRgbToYuv() }.values.toList(),
    "convertYuvToRgb" to ColorMatrix().apply { convertYuvToRgb() }.values.toList(),
)

/** The alpha of every pixel as rows of two-digit hexadecimal numbers. */
private fun rows(bitmap: Bitmap): List<String> =
    List(SIDE) { y -> (0 until SIDE).joinToString("") { "%02x".format(bitmap.getColor(it, y) ushr 24) } }

private fun drawn(effect: PathEffect, path: Path, width: Float): List<String> = rows(
    pixels {
        Canvas(Modifier.fillMaxSize()) { drawPath(path, Color.Black, style = Stroke(width, pathEffect = effect)) }
    },
)

private fun polyline(close: Boolean = false) = Path().apply {
    moveTo(10f, 20f)
    lineTo(110f, 20f)
    lineTo(110f, 50f)
    lineTo(40f, 120f)
    if (close) close()
}

/** A line, then a curve with a corner between them. */
private fun mixed() = Path().apply {
    moveTo(10f, 20f)
    lineTo(80f, 20f)
    quadraticTo(150f, 20f, 100f, 90f)
    lineTo(20f, 130f)
}

private fun stamp() = Path().apply {
    moveTo(0f, 0f)
    lineTo(12f, 3f)
    lineTo(0f, 6f)
    close()
}

private fun lines(): Map<String, Any> {
    val corner = PathEffect.Companion::cornerPathEffect
    fun stamped(phase: Float, style: StampedPathEffectStyle) =
        PathEffect.stampedPathEffect(stamp(), 20f, phase, style)
    val styles = mapOf(
        "translate" to StampedPathEffectStyle.Translate,
        "rotate" to StampedPathEffectStyle.Rotate,
        "morph" to StampedPathEffectStyle.Morph,
    )
    val dash = PathEffect.dashPathEffect(floatArrayOf(14f, 6f), 3f)
    return mapOf(
        "corner-10" to drawn(corner(10f), polyline(), 3f),
        "corner-25" to drawn(corner(25f), polyline(), 3f),
        "corner-25-closed" to drawn(corner(25f), polyline(close = true), 3f),
        "corner-25-mixed" to drawn(corner(25f), mixed(), 3f),
        "chain-dash-of-corner" to drawn(PathEffect.chainPathEffect(dash, corner(25f)), polyline(), 3f),
        "chain-corner-of-dash" to drawn(PathEffect.chainPathEffect(corner(25f), dash), polyline(), 3f),
    ) + styles.flatMap { (name, style) ->
        listOf(0f, 7f, 27f, -7f).map { phase ->
            "stamped-$name-${phase.toInt()}" to drawn(stamped(phase, style), if (name == "morph") mixed() else polyline(), 1f)
        }
    }
}

/** The edges go first: their scenes register the graphics that paths and effects need. */
fun main(arguments: Array<String>) {
    val measured = mapOf(
        "side" to SIDE,
        "edge" to EDGE,
        "edges" to edges(),
        "shadows" to shapes(),
        "matrices" to matrices(),
        "lines" to lines(),
        "meshes" to meshes(arguments.getOrNull(1)?.let(::File)),
    )
    File(arguments[0]).writeText(json(measured))
}
