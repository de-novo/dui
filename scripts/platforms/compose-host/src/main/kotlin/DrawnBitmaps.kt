// Pictures that an application makes of its own drawing with Compose and draws again: a bitmap it
// draws into (ImageBitmap with a Canvas), the same bitmap drawn larger, a graphics layer turned
// into a bitmap (GraphicsLayer.toImageBitmap) and a picture file decoded (decodeToImageBitmap).
// `java … DrawnBitmapsKt COMMANDS OUT` draws each case twice on a surface 48 by 32: with the
// application's own calls, and by replaying the drawing commands that dui converted them to
// (COMMANDS, written by scripts/platforms/compose-drawing.mjs), into OUT/<case>-own.png and
// OUT/<case>-replayed.png. COMMANDS has a block for each case, its name on the first line, and
// one command a line: `fill AARRGGBB` with path tokens paints a path, `image x y width height
// drawingWidth drawingHeight pixelsPerUnit` … `end` draws a nested drawing into that rectangle,
// and `asset x y FILE` draws a picture file of OUT.
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.withFrameNanos
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.drawWithContent
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Rect
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.Paint
import androidx.compose.ui.graphics.Path
import androidx.compose.ui.graphics.asSkiaBitmap
import androidx.compose.ui.graphics.decodeToImageBitmap
import androidx.compose.ui.graphics.layer.drawLayer
import androidx.compose.ui.graphics.rememberGraphicsLayer
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntOffset
import androidx.compose.ui.unit.IntSize
import org.jetbrains.skia.EncodedImageFormat
import org.jetbrains.skia.Image
import java.io.File

private const val WIDTH = 48
private const val HEIGHT = 32
private val red = Color(0xffff0000)
private val blue = Color(0xff0000ff)

private fun png(bitmap: ImageBitmap): ByteArray =
    checkNotNull(Image.makeFromBitmap(bitmap.asSkiaBitmap()).encodeToData(EncodedImageFormat.PNG)).bytes

/** A surface of the cases' size that `draw` paints, as PNG. */
private fun picture(draw: (Canvas) -> Unit): ByteArray {
    val bitmap = ImageBitmap(WIDTH, HEIGHT)
    draw(Canvas(bitmap))
    return png(bitmap)
}

/** The bitmap of the cases: a red rectangle 40 by 20 with a blue circle at its right. */
private fun drawnBitmap(): ImageBitmap {
    val bitmap = ImageBitmap(40, 20)
    Canvas(bitmap).apply {
        drawRect(Rect(0f, 0f, 40f, 20f), Paint().apply { color = red })
        drawCircle(Offset(30f, 10f), 8f, Paint().apply { color = blue })
    }
    return bitmap
}

/** A graphics layer of 30 by 16 that paints a blue rectangle, as a bitmap. */
private fun layerBitmap(): ImageBitmap {
    var made: ImageBitmap? = null
    val scene = ImageComposeScene(30, 16, Density(1f)) {
        val layer = rememberGraphicsLayer()
        Box(
            Modifier.fillMaxSize().drawWithContent {
                layer.record { drawRect(blue, Offset(2f, 2f), Size(26f, 12f)) }
                drawLayer(layer)
            },
        )
        LaunchedEffect(Unit) {
            // The layer has its size once a frame has drawn it.
            withFrameNanos { }
            withFrameNanos { }
            made = layer.toImageBitmap()
        }
    }
    try {
        for (frame in 0..5) scene.render(frame * 16_000_000L)
    } finally {
        scene.close()
    }
    return checkNotNull(made) { "the layer gave no bitmap" }
}

/** The cases, each drawing with the application's own calls. */
private fun cases(folder: File): Map<String, (Canvas) -> Unit> = mapOf(
    "bitmap" to { canvas -> canvas.drawImage(drawnBitmap(), Offset(4f, 6f), Paint()) },
    "bitmap-scaled" to { canvas ->
        canvas.drawImageRect(drawnBitmap(), IntOffset.Zero, IntSize(40, 20), IntOffset.Zero, IntSize(WIDTH, HEIGHT), Paint())
    },
    "layer-bitmap" to { canvas -> canvas.drawImage(layerBitmap(), Offset(8f, 4f), Paint()) },
    "decoded" to { canvas -> canvas.drawImage(File(folder, "decoded.png").readBytes().decodeToImageBitmap(), Offset(2f, 3f), Paint()) },
)

/** A path from the tokens of a `fill` line: M x y, L x y, C x1 y1 x2 y2 x y, O cx cy r, Z. */
private fun pathOf(tokens: List<String>): Path {
    val path = Path()
    var index = 0
    fun next() = tokens[index++].toFloat()
    while (index < tokens.size) {
        when (val token = tokens[index++]) {
            "M" -> path.moveTo(next(), next())
            "L" -> path.lineTo(next(), next())
            "C" -> path.cubicTo(next(), next(), next(), next(), next(), next())
            "O" -> {
                val (x, y, radius) = Triple(next(), next(), next())
                path.addOval(Rect(x - radius, y - radius, x + radius, y + radius))
            }
            "Z" -> path.close()
            else -> error("no path token $token")
        }
    }
    return path
}

/** Replays `lines` from `start` onto `canvas` until an `end`, and returns the index after it. */
private fun replay(lines: List<List<String>>, start: Int, canvas: Canvas, folder: File): Int {
    var index = start
    while (index < lines.size) {
        val line = lines[index++]
        when (line[0]) {
            "fill" -> canvas.drawPath(pathOf(line.drop(2)), Paint().apply { color = Color(java.lang.Long.parseLong(line[1], 16)) })
            "image" -> {
                val numbers = line.drop(1).map { it.toFloat() }
                val (x, y, width, height) = numbers
                val (drawingWidth, drawingHeight, scale) = numbers.drop(4)
                val bitmap = ImageBitmap((drawingWidth * scale).toInt(), (drawingHeight * scale).toInt())
                val inner = Canvas(bitmap)
                inner.scale(scale, scale)
                index = replay(lines, index, inner, folder)
                val place = IntOffset(x.toInt(), y.toInt())
                canvas.drawImageRect(bitmap, IntOffset.Zero, IntSize(bitmap.width, bitmap.height), place, IntSize(width.toInt(), height.toInt()), Paint())
            }
            "asset" -> canvas.drawImage(File(folder, line[3]).readBytes().decodeToImageBitmap(), Offset(line[1].toFloat(), line[2].toFloat()), Paint())
            "end" -> return index
            else -> error("no replay command ${line[0]}")
        }
    }
    return index
}

fun main(args: Array<String>) {
    val (commands, out) = args.map(::File)
    out.mkdirs()
    // A scene registers the graphics of Compose, which a bitmap needs before any scene draws.
    ImageComposeScene(1, 1, Density(1f)) {}.close()
    // The picture file of `decoded`: the bitmap of the cases, as an application ships one.
    File(out, "decoded.png").writeBytes(png(drawnBitmap()))
    val replays = commands.readText().split("\n\n").filter { it.isNotBlank() }.associate { block ->
        val lines = block.trim().lines()
        lines[0] to lines.drop(1).map { it.trim().split(Regex("\\s+")) }
    }
    for ((name, own) in cases(out)) {
        File(out, "$name-own.png").writeBytes(picture(own))
        val lines = replays[name] ?: error("no commands for $name")
        File(out, "$name-replayed.png").writeBytes(picture { replay(lines, 0, it, out) })
    }
}
