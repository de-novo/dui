package sh.dui.round2

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.os.Build
import android.util.DisplayMetrics
import android.view.View
import java.io.File
import java.io.FileOutputStream
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject
import org.robolectric.RuntimeEnvironment

internal data class Diff(var area: Int = 0, var any: Int = 0, var over20: Int = 0, var maxDelta: Int = 0)

internal fun px(dp: Double, density: Float) = (dp * density.toDouble()).roundToInt()

internal fun androidColor(hex: String): Int = (0xFF000000L or hex.removePrefix("#").toLong(16)).toInt()

internal fun rectJson(rect: IntArray) = JSONObject()
    .put("x", rect[0]).put("y", rect[1]).put("width", rect[2]).put("height", rect[3])

internal fun placedRect(bounds: androidx.compose.ui.geometry.Rect): IntArray {
    val left = bounds.left.roundToInt()
    val top = bounds.top.roundToInt()
    val right = bounds.right.roundToInt()
    val bottom = bounds.bottom.roundToInt()
    return intArrayOf(left, top, right - left, bottom - top)
}

internal fun relativeTo(root: View, view: View): IntArray {
    var x = 0
    var y = 0
    var current: View? = view
    while (current != null && current !== root) {
        x += current.left
        y += current.top
        current = current.parent as? View
    }
    return intArrayOf(x, y, view.width, view.height)
}

internal fun densityJson(metrics: DisplayMetrics) = JSONObject()
    .put("density", metrics.density.toDouble())
    .put("densityDpi", metrics.densityDpi)
    .put("scaledDensity", metrics.scaledDensity.toDouble())
    .put("fontScale", metrics.scaledDensity.toDouble() / metrics.density.toDouble())
    .put("qualifiers", RuntimeEnvironment.getQualifiers())

internal fun oracle(): JSONObject {
    val version = org.robolectric.RobolectricTestRunner::class.java.`package`?.implementationVersion
    return JSONObject()
        .put(
            "label",
            "org.robolectric:robolectric:${version ?: "unknown"} @GraphicsMode(NATIVE) @Config(sdk=33) " +
                "android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise " +
                "ComposeView.draw onto the same native Canvas. View pixels are View.draw. Not an emulator framebuffer. " +
                "HardwareRenderer.syncAndDraw is not called.",
        )
        .put("robolectricPackageVersion", version ?: JSONObject.NULL)
        .put("graphicsMode", "NATIVE")
        .put("sdk", Build.VERSION.SDK_INT)
        .put("java", System.getProperty("java.version"))
        .put("os", "${System.getProperty("os.name")} ${System.getProperty("os.arch")} ${System.getProperty("os.version")}")
}

internal fun nativeProbe(out: File): JSONObject {
    val bitmap = Bitmap.createBitmap(4, 4, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.RED)
    val pixel = bitmap.getPixel(1, 1)
    writePng(bitmap, File(out, "native-probe.png"))
    return JSONObject()
        .put("canvas", canvas.javaClass.name)
        .put("bitmapConfig", bitmap.config?.name)
        .put("drew", "#ff0000")
        .put("pixel", JSONArray(listOf(AndroidColor.red(pixel), AndroidColor.green(pixel), AndroidColor.blue(pixel), AndroidColor.alpha(pixel))))
        .put("matchesDrawnColor", pixel == AndroidColor.RED)
}

internal fun compositorAttempt(): JSONObject {
    return try {
        val renderer = android.graphics.HardwareRenderer()
        val node = android.graphics.RenderNode("round2-probe")
        node.setPosition(0, 0, 4, 4)
        val canvas = node.beginRecording()
        canvas.drawColor(AndroidColor.RED)
        node.endRecording()
        renderer.setContentRoot(node)
        JSONObject()
            .put("constructed", true)
            .put("syncAndDraw", "not called: HardwareRenderer needs a Surface, and no emulator framebuffer is available")
            .put("classes", "${renderer.javaClass.name}, ${node.javaClass.name}, ${canvas.javaClass.name}")
    } catch (thrown: Throwable) {
        JSONObject().put("constructed", false).put("error", "${thrown.javaClass.name}: ${thrown.message}")
    }
}

internal fun loadable(name: String): Boolean = try {
    Class.forName(name)
    true
} catch (_: Throwable) {
    false
}

internal fun nonblank(bitmap: Bitmap): Int {
    val pixels = pixels(bitmap)
    var count = 0
    for (pixel in pixels) {
        if (AndroidColor.red(pixel) < 250 || AndroidColor.green(pixel) < 250 || AndroidColor.blue(pixel) < 250) count += 1
    }
    return count
}

internal fun channelDelta(left: Int, right: Int): Int = max(
    abs(AndroidColor.red(left) - AndroidColor.red(right)),
    max(abs(AndroidColor.green(left) - AndroidColor.green(right)), abs(AndroidColor.blue(left) - AndroidColor.blue(right))),
)

internal fun compare(left: Bitmap, right: Bitmap): Diff {
    val limit = Diff()
    val width = min(left.width, right.width)
    val height = min(left.height, right.height)
    limit.area = width * height
    val a = pixels(left)
    val b = pixels(right)
    for (y in 0 until height) {
        for (x in 0 until width) {
            val delta = channelDelta(a[y * left.width + x], b[y * right.width + x])
            if (delta > 0) limit.any += 1
            if (delta > 20) limit.over20 += 1
            if (delta > limit.maxDelta) limit.maxDelta = delta
        }
    }
    return limit
}

internal fun diffJson(count: Diff) = JSONObject()
    .put("pixels", count.area)
    .put("deltaOver0", count.any)
    .put("deltaOver20", count.over20)
    .put("maxDelta", count.maxDelta)

internal fun countColor(bitmap: Bitmap, color: Int): Int {
    val pixels = pixels(bitmap)
    var count = 0
    for (pixel in pixels) if (channelDelta(pixel, color) == 0) count += 1
    return count
}

internal fun countColorOutside(bitmap: Bitmap, color: Int, rect: IntArray): Int {
    val pixels = pixels(bitmap)
    var count = 0
    val right = rect[0] + rect[2]
    val bottom = rect[1] + rect[3]
    for (y in 0 until bitmap.height) {
        for (x in 0 until bitmap.width) {
            val outside = x < rect[0] || y < rect[1] || x >= right || y >= bottom
            if (outside && channelDelta(pixels[y * bitmap.width + x], color) == 0) count += 1
        }
    }
    return count
}

internal fun sample(bitmap: Bitmap, x: Int, y: Int): JSONArray {
    if (x < 0 || y < 0 || x >= bitmap.width || y >= bitmap.height) {
        return JSONArray().put("out").put(x).put(y)
    }
    val pixel = bitmap.getPixel(x, y)
    return JSONArray(listOf(x, y, AndroidColor.red(pixel), AndroidColor.green(pixel), AndroidColor.blue(pixel)))
}

internal fun near(bitmap: Bitmap, x: Int, y: Int, color: Int): Boolean {
    if (x < 0 || y < 0 || x >= bitmap.width || y >= bitmap.height) return false
    return channelDelta(bitmap.getPixel(x, y), color) <= 20
}

internal fun pixels(bitmap: Bitmap): IntArray {
    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    return pixels
}

internal fun writePng(bitmap: Bitmap, file: File) {
    file.parentFile?.mkdirs()
    FileOutputStream(file).use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
}

internal fun render(root: View, widthPx: Int, heightPx: Int): Bitmap {
    val widthSpec = View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY)
    val heightSpec = View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY)
    root.measure(widthSpec, heightSpec)
    root.layout(0, 0, widthPx, heightPx)
    val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    root.draw(canvas)
    return bitmap
}

internal fun writePlates(out: File, name: String, plates: List<Plate>) {
    for ((width, group) in plates.groupBy { it.width }) {
        val ordered = group.sortedBy { it.label }
        if (ordered.isEmpty()) continue
        val columns = ordered.first().columns
        val cellW = 220
        val cellH = 130
        val plate = Bitmap.createBitmap(columns.size * cellW, ordered.size * cellH, Bitmap.Config.ARGB_8888)
        plate.eraseColor(AndroidColor.WHITE)
        ordered.forEachIndexed { row, item ->
            item.columns.forEachIndexed { column, (_, bitmap) ->
                blit(plate, crop(bitmap, cellW, cellH), column * cellW, row * cellH)
            }
        }
        writePng(plate, File(out, "$name-$width.png"))
    }
}

internal fun deltaBitmap(left: Bitmap, right: Bitmap, width: Int, height: Int): Bitmap {
    val cropW = min(width, min(left.width, right.width))
    val cropH = min(height, min(left.height, right.height))
    val image = Bitmap.createBitmap(cropW, cropH, Bitmap.Config.ARGB_8888)
    for (y in 0 until cropH) {
        for (x in 0 until cropW) {
            val delta = channelDelta(left.getPixel(x, y), right.getPixel(x, y))
            image.setPixel(
                x,
                y,
                when {
                    delta > 20 -> AndroidColor.rgb(196, 32, 42)
                    delta > 0 -> AndroidColor.rgb(176, 176, 255)
                    else -> AndroidColor.WHITE
                },
            )
        }
    }
    return image
}

private fun crop(bitmap: Bitmap, width: Int, height: Int): Bitmap {
    val cropW = min(width, bitmap.width)
    val cropH = min(height, bitmap.height)
    return Bitmap.createBitmap(bitmap, 0, 0, cropW, cropH)
}

private fun blit(dest: Bitmap, source: Bitmap, left: Int, top: Int) {
    Canvas(dest).drawBitmap(source, left.toFloat(), top.toFloat(), null)
}

internal fun withinRepeat(candidate: Diff, repeat: Diff) = candidate.over20 <= repeat.over20
