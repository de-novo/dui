package sh.dui.clipisolate

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.Paint
import android.os.Build
import android.view.View
import java.io.File
import java.io.FileOutputStream
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject

internal data class Diff(var area: Int = 0, var any: Int = 0, var over20: Int = 0, var maxDelta: Int = 0)

internal data class Plate(val label: String, val width: Int, val columns: List<Pair<String, Bitmap>>)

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
        .put("declaredRobolectric", "4.16.1")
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
        val node = android.graphics.RenderNode("clip-isolate-probe")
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
    val values = pixels(bitmap)
    var count = 0
    for (pixel in values) if (channelDelta(pixel, color) == 0) count += 1
    return count
}

internal fun countColorWhere(bitmap: Bitmap, color: Int, accept: (Int, Int) -> Boolean): Int {
    val values = pixels(bitmap)
    var count = 0
    for (y in 0 until bitmap.height) {
        for (x in 0 until bitmap.width) {
            if (accept(x, y) && channelDelta(values[y * bitmap.width + x], color) == 0) count += 1
        }
    }
    return count
}

internal fun insideRect(x: Int, y: Int, rect: IntArray): Boolean {
    return x >= rect[0] && y >= rect[1] && x < rect[0] + rect[2] && y < rect[1] + rect[3]
}

internal fun countColorOutside(bitmap: Bitmap, color: Int, rect: IntArray): Int {
    return countColorWhere(bitmap, color) { x, y -> !insideRect(x, y, rect) }
}

internal fun sample(bitmap: Bitmap, x: Int, y: Int): JSONArray {
    if (x < 0 || y < 0 || x >= bitmap.width || y >= bitmap.height) {
        return JSONArray().put("out").put(x).put(y)
    }
    val pixel = bitmap.getPixel(x, y)
    return JSONArray(listOf(x, y, AndroidColor.red(pixel), AndroidColor.green(pixel), AndroidColor.blue(pixel)))
}

internal fun pixels(bitmap: Bitmap): IntArray {
    val values = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(values, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    return values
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

internal fun writePlates(out: File, name: String, plates: List<Plate>) {
    val labelH = 16
    val cellW = 240
    val cellH = 160
    val paint = Paint(Paint.ANTI_ALIAS_FLAG).apply {
        color = AndroidColor.BLACK
        textSize = 11f
    }
    for ((width, group) in plates.groupBy { it.width }) {
        val ordered = group.sortedBy { it.label }
        if (ordered.isEmpty()) continue
        val columns = ordered.first().columns
        val plate = Bitmap.createBitmap(columns.size * cellW, ordered.size * (cellH + labelH), Bitmap.Config.ARGB_8888)
        plate.eraseColor(AndroidColor.WHITE)
        val canvas = Canvas(plate)
        ordered.forEachIndexed { row, item ->
            item.columns.forEachIndexed { column, (columnName, bitmap) ->
                val left = column * cellW
                val top = row * (cellH + labelH)
                canvas.drawText("$columnName ${item.label}", left + 2f, top + 12f, paint)
                canvas.drawBitmap(crop(bitmap, cellW, cellH), left.toFloat(), (top + labelH).toFloat(), null)
            }
        }
        writePng(plate, File(out, "$name-$width.png"))
    }
}

private fun crop(bitmap: Bitmap, width: Int, height: Int): Bitmap {
    val cropW = min(width, bitmap.width)
    val cropH = min(height, bitmap.height)
    return Bitmap.createBitmap(bitmap, 0, 0, cropW, cropH)
}

internal fun withinRepeat(candidate: Diff, repeat: Diff) = candidate.over20 <= repeat.over20

internal fun sha256(file: File): String {
    val digest = java.security.MessageDigest.getInstance("SHA-256").digest(file.readBytes())
    return digest.joinToString("") { "%02x".format(it) }
}

internal fun sameRect(left: IntArray, right: IntArray): Boolean {
    return left.size == right.size && left.indices.all { left[it] == right[it] }
}
