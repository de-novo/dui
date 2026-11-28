package sh.dui.listnav

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.drawable.ColorDrawable
import android.os.Build
import android.view.View
import android.view.ViewGroup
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

internal data class Item(val key: String, val label: String)

internal data class Seen(val key: String, val index: Int, val offset: Int, val size: Int)

internal fun px(dp: Double, density: Float) = (dp * density.toDouble()).roundToInt().coerceAtLeast(0)

internal fun androidColor(hex: String): Int = (0xFF000000L or hex.removePrefix("#").toLong(16)).toInt()

internal fun itemColor(key: String): Int = when (key) {
    "a" -> androidColor("#921c36")
    "b" -> androidColor("#c4a574")
    "c" -> androidColor("#16745c")
    "d" -> androidColor("#1d4e89")
    "e" -> androidColor("#e07a1f")
    else -> androidColor("#5c5c5c")
}

internal fun stableId(key: String): Long {
    var hash = 1125899906842597L
    for (ch in key) hash = hash * 31 + ch.code
    return hash
}

internal fun oracle(): JSONObject {
    val version = org.robolectric.RobolectricTestRunner::class.java.`package`?.implementationVersion
    return JSONObject()
        .put(
            "label",
            "org.robolectric:robolectric:${version ?: "unknown"} @GraphicsMode(NATIVE) @Config(sdk=33) " +
                "android.graphics.Canvas. Compose pixels are captureToImage when that call returns, otherwise " +
                "ComposeView.draw onto the same native Canvas. View pixels are View.draw. " +
                "List identity is LazyListItemInfo.key and RecyclerView stable item ids. " +
                "Navigation history is NavController.currentBackStack. Not an emulator framebuffer.",
        )
        .put("robolectricPackageVersion", version ?: JSONObject.NULL)
        .put("graphicsMode", "NATIVE")
        .put("sdk", Build.VERSION.SDK_INT)
        .put("java", System.getProperty("java.version"))
        .put("os", "${System.getProperty("os.name")} ${System.getProperty("os.arch")} ${System.getProperty("os.version")}")
        .put("qualifiers", RuntimeEnvironment.getQualifiers())
}

internal fun classProbe(name: String): JSONObject {
    return try {
        val type = Class.forName(name)
        JSONObject()
            .put("loadable", true)
            .put("class", type.name)
            .put("jar", type.protectionDomain?.codeSource?.location?.toString() ?: JSONObject.NULL)
    } catch (thrown: Throwable) {
        JSONObject()
            .put("loadable", false)
            .put("class", name)
            .put("error", "${thrown.javaClass.name}: ${thrown.message}")
    }
}

internal fun nonblank(bitmap: Bitmap): Int {
    var count = 0
    for (y in 0 until bitmap.height) {
        for (x in 0 until bitmap.width) {
            val pixel = bitmap.getPixel(x, y)
            if (AndroidColor.red(pixel) < 250 || AndroidColor.green(pixel) < 250 || AndroidColor.blue(pixel) < 250) count += 1
        }
    }
    return count
}

internal fun sample(bitmap: Bitmap, x: Int, y: Int): JSONArray {
    if (x < 0 || y < 0 || x >= bitmap.width || y >= bitmap.height) return JSONArray().put("out").put(x).put(y)
    val pixel = bitmap.getPixel(x, y)
    return JSONArray(listOf(x, y, AndroidColor.red(pixel), AndroidColor.green(pixel), AndroidColor.blue(pixel)))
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
    for (y in 0 until height) {
        for (x in 0 until width) {
            val delta = channelDelta(left.getPixel(x, y), right.getPixel(x, y))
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

internal fun writePng(bitmap: Bitmap, file: File) {
    file.parentFile?.mkdirs()
    FileOutputStream(file).use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
}

internal fun crop(bitmap: Bitmap, x: Int, y: Int, width: Int, height: Int): Bitmap {
    val left = x.coerceIn(0, bitmap.width - 1)
    val top = y.coerceIn(0, bitmap.height - 1)
    val cropW = min(width, bitmap.width - left).coerceAtLeast(1)
    val cropH = min(height, bitmap.height - top).coerceAtLeast(1)
    return Bitmap.createBitmap(bitmap, left, top, cropW, cropH)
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

internal fun hierarchy(view: View, depth: Int = 0): JSONObject {
    val node = JSONObject()
        .put("class", view.javaClass.simpleName)
        .put("width", view.width)
        .put("height", view.height)
    val key = view.getTag(R.id.item_key) as? String
    val route = view.getTag(R.id.route_label) as? String
    if (key != null) node.put("itemKey", key)
    if (route != null) node.put("routeLabel", route)
    val background = view.background
    if (background is ColorDrawable) node.put("background", String.format("#%08x", background.color))
    if (depth < 5 && view is ViewGroup) {
        val children = JSONArray()
        for (index in 0 until view.childCount) children.put(hierarchy(view.getChildAt(index), depth + 1))
        node.put("children", children)
    }
    return node
}

internal fun strings(array: org.json.JSONArray): List<String> = List(array.length()) { array.getString(it) }

internal fun placedRect(bounds: androidx.compose.ui.geometry.Rect): IntArray {
    val left = bounds.left.roundToInt()
    val top = bounds.top.roundToInt()
    val right = bounds.right.roundToInt()
    val bottom = bounds.bottom.roundToInt()
    return intArrayOf(left, top, right - left, bottom - top)
}
