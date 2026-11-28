package sh.dui.overlay

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.os.Build
import android.util.DisplayMetrics
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.requiredSize
import androidx.compose.foundation.layout.size
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.layout.boundsInRoot
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.unit.dp
import java.io.File
import java.io.FileOutputStream
import kotlin.math.abs
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

// Compose Box is the reference. Android View replays plan.operation
// "layered-views": FrameLayout parent at plan.fields.offsets.parent, child at
// plan.fields.offsets.child, gravity TOP|START. Width, height and color stay
// in the authored fixture because lowering drops them. clipChildren stays at
// the FrameLayout default.
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33])
class OverlayPilotTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun pilot() {
        val out = File(System.getProperty("overlay.out") ?: "evidence")
        val planFile = File(System.getProperty("overlay.plan") ?: "evidence/plan.json")
        out.mkdirs()
        val document = JSONObject(planFile.readText())
        val report = JSONObject()
        val rows = JSONArray()
        val renders = JSONArray()
        report.put("rows", rows)
        report.put("renders", renders)
        try {
            report.put("oracle", oracle())
            report.put("nativeProbe", nativeProbe(out))
            report.put("compositor", compositorAttempt())
            report.put("definition", definition(document))
            val viewports = document.getJSONArray("viewports")
            val cases = document.getJSONArray("cases")
            val plates = mutableListOf<PlateRow>()
            val holder = SceneHolder()
            composeRule.setContent {
                holder.frame
                Scene(holder.logicalW, holder.logicalH, holder.parent, holder.child, holder.placed)
            }
            for (caseIndex in 0 until cases.length()) {
                val item = cases.getJSONObject(caseIndex)
                val plan = item.getJSONObject("plan")
                require(plan.getString("operation") == "layered-views")
                val fields = plan.getJSONObject("fields")
                require(fields.getString("alignment") == "topStart")
                val offsets = fields.getJSONObject("offsets")
                val parentOffset = point(offsets.getJSONObject("parent"))
                val childOffset = point(offsets.getJSONObject("child"))
                val authored = item.getJSONObject("authored")
                val parent = box(authored.getJSONObject("parent"))
                val child = box(authored.getJSONObject("child"))
                require(parentOffset.x == parent.x && parentOffset.y == parent.y)
                require(childOffset.x == child.x && childOffset.y == child.y)
                for (viewportIndex in 0 until viewports.length()) {
                    val viewport = viewports.getJSONObject(viewportIndex)
                    val logicalW = viewport.getInt("width")
                    val logicalH = viewport.getInt("height")
                    val passes = arrayOf("a", "b")
                    val compose = mutableMapOf<String, Bitmap>()
                    val view = mutableMapOf<String, Bitmap>()
                    val composeMeta = JSONObject()
                    val viewMeta = JSONObject()
                    holder.logicalW = logicalW
                    holder.logicalH = logicalH
                    holder.parent = parent
                    holder.child = child
                    for (pass in passes) {
                        holder.frame += 1
                        composeRule.waitForIdle()
                        val density = composeRule.density.density
                        val expectedW = px(logicalW.toDouble(), density)
                        val expectedH = px(logicalH.toDouble(), density)
                        val (bitmap, kind) = captureCompose(expectedW, expectedH)
                        compose[pass] = bitmap
                        writePng(bitmap, File(out, "compose-${item.getString("id")}-$logicalW-$pass.png"))
                        composeMeta.put(pass, composePassMeta(bitmap, holder.placed, kind, density))
                    }
                    for (pass in passes) {
                        val drawn = drawView(logicalW, logicalH, parent, child)
                        view[pass] = drawn.bitmap
                        writePng(drawn.bitmap, File(out, "view-${item.getString("id")}-$logicalW-$pass.png"))
                        viewMeta.put(pass, drawn.meta)
                    }
                    renders.put(JSONObject()
                        .put("id", item.getString("id"))
                        .put("width", logicalW)
                        .put("height", logicalH)
                        .put("compose", composeMeta)
                        .put("view", viewMeta))
                    rows.put(scoreRow(
                        document, item, logicalW, logicalH,
                        compose.getValue("a"), compose.getValue("b"),
                        view.getValue("a"), view.getValue("b"),
                        composeMeta.getJSONObject("a"), viewMeta.getJSONObject("a"),
                    ))
                    plates.add(PlateRow("${item.getString("id")}-$logicalW", logicalW, compose.getValue("a"), view.getValue("a")))
                }
            }
            writePlates(out, plates)
            report.put("status", "recorded")
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("overlay-pilot status=${report.optString("status")} rows=${rows.length()} out=${out.absolutePath}")
        }
    }
}

private data class PaintBox(val x: Double, val y: Double, val width: Double, val height: Double, val color: String)
private data class Point(val x: Double, val y: Double)
private class Placed {
    var parent = intArrayOf(0, 0, 0, 0)
    var child = intArrayOf(0, 0, 0, 0)
    var hits = 0
}

private class SceneHolder {
    var frame by mutableStateOf(0)
    var logicalW by mutableStateOf(1)
    var logicalH by mutableStateOf(1)
    var parent by mutableStateOf(PaintBox(0.0, 0.0, 1.0, 1.0, "#ffffff"))
    var child by mutableStateOf(PaintBox(0.0, 0.0, 1.0, 1.0, "#ffffff"))
    val placed = Placed()
}
private class PlateRow(val label: String, val width: Int, val reference: Bitmap, val candidate: Bitmap)
private class Drawn(val bitmap: Bitmap, val meta: JSONObject)

private fun point(value: JSONObject) = Point(value.getDouble("x"), value.getDouble("y"))

private fun box(value: JSONObject) = PaintBox(
    value.getDouble("x"), value.getDouble("y"), value.getDouble("width"), value.getDouble("height"), value.getString("color"),
)

private fun androidColor(hex: String): Int = (0xFF000000L or hex.removePrefix("#").toLong(16)).toInt()

private fun composeColor(hex: String): Color = Color(androidColor(hex))

private fun rectJson(x: Int, y: Int, width: Int, height: Int) = JSONObject()
    .put("x", x).put("y", y).put("width", width).put("height", height)

private fun placedRect(bounds: androidx.compose.ui.geometry.Rect): IntArray {
    val left = bounds.left.roundToInt()
    val top = bounds.top.roundToInt()
    val right = bounds.right.roundToInt()
    val bottom = bounds.bottom.roundToInt()
    return intArrayOf(left, top, right - left, bottom - top)
}

@Composable
private fun Scene(logicalW: Int, logicalH: Int, parent: PaintBox, child: PaintBox, placed: Placed) {
    Box(Modifier.requiredSize(logicalW.dp, logicalH.dp).background(Color.White)) {
        Box(
            Modifier
                .offset(parent.x.dp, parent.y.dp)
                .size(parent.width.dp, parent.height.dp)
                .background(composeColor(parent.color))
                .onGloballyPositioned {
                    placed.parent = placedRect(it.boundsInRoot())
                    placed.hits += 1
                },
        ) {
            Box(
                Modifier
                    .offset(child.x.dp, child.y.dp)
                    .size(child.width.dp, child.height.dp)
                    .background(composeColor(child.color))
                    .onGloballyPositioned { placed.child = placedRect(it.boundsInRoot()) },
            )
        }
    }
}

private fun OverlayPilotTest.captureCompose(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
    try {
        val image = composeRule.onRoot().captureToImage().asAndroidBitmap().copy(Bitmap.Config.ARGB_8888, false)
        if (image.width == expectedW && image.height == expectedH) return image to "compose-captureToImage"
        return drawComposeContent(expectedW, expectedH) to "compose-view-draw-after-capture-${image.width}x${image.height}"
    } catch (thrown: Throwable) {
        return drawComposeContent(expectedW, expectedH) to "compose-view-draw-after-${thrown.javaClass.simpleName}"
    }
}

private fun OverlayPilotTest.drawComposeContent(widthPx: Int, heightPx: Int): Bitmap {
    val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
    val composeView = content.getChildAt(0)
    val widthSpec = View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY)
    val heightSpec = View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY)
    composeView.measure(widthSpec, heightSpec)
    composeView.layout(0, 0, widthPx, heightPx)
    composeRule.waitForIdle()
    val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    composeView.draw(canvas)
    return bitmap
}

private fun drawView(logicalW: Int, logicalH: Int, parent: PaintBox, child: PaintBox): Drawn {
    val controller = Robolectric.buildActivity(ComponentActivity::class.java).setup()
    val activity = controller.get()
    val metrics = activity.resources.displayMetrics
    val widthPx = px(logicalW.toDouble(), metrics.density)
    val heightPx = px(logicalH.toDouble(), metrics.density)
    val root = FrameLayout(activity)
    root.setBackgroundColor(AndroidColor.WHITE)
    val stage = FrameLayout(activity)
    stage.setBackgroundColor(androidColor(parent.color))
    val badge = View(activity)
    badge.setBackgroundColor(androidColor(child.color))
    val stageParams = FrameLayout.LayoutParams(px(parent.width, metrics.density), px(parent.height, metrics.density))
    stageParams.leftMargin = px(parent.x, metrics.density)
    stageParams.topMargin = px(parent.y, metrics.density)
    stageParams.gravity = Gravity.TOP or Gravity.START
    val badgeParams = FrameLayout.LayoutParams(px(child.width, metrics.density), px(child.height, metrics.density))
    badgeParams.leftMargin = px(child.x, metrics.density)
    badgeParams.topMargin = px(child.y, metrics.density)
    badgeParams.gravity = Gravity.TOP or Gravity.START
    stage.addView(badge, badgeParams)
    root.addView(stage, stageParams)
    activity.setContentView(root)
    val widthSpec = View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY)
    val heightSpec = View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY)
    root.measure(widthSpec, heightSpec)
    root.layout(0, 0, widthPx, heightPx)
    val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    root.draw(canvas)
    val stageAt = relativeTo(root, stage)
    val badgeAt = relativeTo(root, badge)
    val meta = densityJson(metrics)
        .put("kind", "view-canvas-draw")
        .put("pixelWidth", bitmap.width)
        .put("pixelHeight", bitmap.height)
        .put("logicalWidth", logicalW)
        .put("logicalHeight", logicalH)
        .put("clipChildren", stage.clipChildren)
        .put("clipToPadding", stage.clipToPadding)
        .put("gravity", "TOP|START")
        .put("layout", JSONObject()
            .put("parent", rectJson(stageAt[0], stageAt[1], stageAt[2], stageAt[3]))
            .put("child", rectJson(badgeAt[0], badgeAt[1], badgeAt[2], badgeAt[3])))
    controller.pause().stop().destroy()
    return Drawn(bitmap, meta)
}

private fun relativeTo(root: View, view: View): IntArray {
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

private fun px(dp: Double, density: Float) = (dp * density.toDouble()).roundToInt()

private fun composePassMeta(bitmap: Bitmap, placed: Placed, kind: String, composeDensity: Float): JSONObject {
    val metrics = RuntimeEnvironment.getApplication().resources.displayMetrics
    return densityJson(metrics)
        .put("composeDensity", composeDensity.toDouble())
        .put("kind", kind)
        .put("pixelWidth", bitmap.width)
        .put("pixelHeight", bitmap.height)
        .put("placementHits", placed.hits)
        .put("layout", JSONObject()
            .put("parent", rectJson(placed.parent[0], placed.parent[1], placed.parent[2], placed.parent[3]))
            .put("child", rectJson(placed.child[0], placed.child[1], placed.child[2], placed.child[3])))
}

private fun densityJson(metrics: DisplayMetrics) = JSONObject()
    .put("density", metrics.density.toDouble())
    .put("densityDpi", metrics.densityDpi)
    .put("scaledDensity", metrics.scaledDensity.toDouble())
    .put("xdpi", metrics.xdpi.toDouble())
    .put("ydpi", metrics.ydpi.toDouble())
    .put("qualifiers", RuntimeEnvironment.getQualifiers())

private fun oracle(): JSONObject {
    val version = org.robolectric.RobolectricTestRunner::class.java.`package`?.implementationVersion
    return JSONObject()
        .put("label", "org.robolectric:robolectric:${version ?: "4.16.1"} @GraphicsMode(NATIVE) @Config(sdk=33) android.graphics.Canvas via Compose captureToImage and View.draw. Not an emulator framebuffer.")
        .put("robolectricPackageVersion", version ?: JSONObject.NULL)
        .put("graphicsMode", "NATIVE")
        .put("sdk", Build.VERSION.SDK_INT)
        .put("java", System.getProperty("java.version"))
        .put("os", "${System.getProperty("os.name")} ${System.getProperty("os.arch")} ${System.getProperty("os.version")}")
}

private fun nativeProbe(out: File): JSONObject {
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

private fun compositorAttempt(): JSONObject {
    return try {
        val renderer = android.graphics.HardwareRenderer()
        val node = android.graphics.RenderNode("overlay-probe")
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
        JSONObject()
            .put("constructed", false)
            .put("error", "${thrown.javaClass.name}: ${thrown.message}")
    }
}

private fun definition(document: JSONObject) = JSONObject()
    .put("mismatch", "max absolute RGB channel difference")
    .put("over20", document.getString("mismatch"))
    .put("nonblank", document.getString("nonblank"))
    .put("region", document.getJSONObject("region"))
    .put("plate", "top-left 220×130, red means channel delta > 20, blue means delta 1 through 20")
    .put("inkExact", "pixels whose RGB equals the authored color")
    .put("negativeOrigin", "child offset is the positive child offset with the sign flipped")
    .put("candidateExceedsReferenceRepeat", "whole-frame delta>20 count of View pass a against Compose pass a is greater than Compose pass a against pass b")
    .put("density", "DisplayMetrics of the Robolectric configuration. The harness does not call setDensityDpi.")

private data class DiffCount(var area: Int = 0, var any: Int = 0, var over20: Int = 0, var maxDelta: Int = 0)

private fun scoreRow(
    document: JSONObject,
    item: JSONObject,
    logicalW: Int,
    logicalH: Int,
    composeA: Bitmap,
    composeB: Bitmap,
    viewA: Bitmap,
    viewB: Bitmap,
    composeMeta: JSONObject,
    viewMeta: JSONObject,
): JSONObject {
    val region = document.getJSONObject("region")
    val regionRect = intArrayOf(region.getInt("x"), region.getInt("y"), region.getInt("width"), region.getInt("height"))
    val authored = item.getJSONObject("authored")
    val parent = authored.getJSONObject("parent")
    val child = authored.getJSONObject("child")
    val expected = item.getJSONObject("parentLocalVisual")
    val parentColor = androidColor(parent.getString("color"))
    val childColor = androidColor(child.getString("color"))
    val childVisual = expected.getJSONObject("child")
    val repeatWhole = compare(composeA, composeB, null)
    val repeatRegion = compare(composeA, composeB, regionRect)
    val againstWhole = compare(composeA, viewA, null)
    val againstRegion = compare(composeA, viewA, regionRect)
    val viewRepeat = compare(viewA, viewB, null)
    val cx = (childVisual.getDouble("x") + childVisual.getDouble("width") / 2).roundToInt()
    val cy = (childVisual.getDouble("y") + childVisual.getDouble("height") / 2).roundToInt()
    val px = (parent.getDouble("x") + parent.getDouble("width") - 8).roundToInt()
    val py = (parent.getDouble("y") + parent.getDouble("height") - 8).roundToInt()
    return JSONObject()
        .put("id", item.getString("id"))
        .put("width", logicalW)
        .put("height", logicalH)
        .put("pixelSize", JSONObject()
            .put("composeA", JSONArray(listOf(composeA.width, composeA.height)))
            .put("viewA", JSONArray(listOf(viewA.width, viewA.height))))
        .put("density", JSONObject()
            .put("compose", composeMeta)
            .put("view", viewMeta))
        .put("nonblank", JSONObject()
            .put("composeA", nonblank(composeA))
            .put("composeB", nonblank(composeB))
            .put("viewA", nonblank(viewA))
            .put("viewB", nonblank(viewB)))
        .put("referenceRepeat", JSONObject().put("whole", diffJson(repeatWhole)).put("region360x300", diffJson(repeatRegion)))
        .put("viewRepeat", JSONObject().put("whole", diffJson(viewRepeat)))
        .put("viewAgainstCompose", JSONObject().put("whole", diffJson(againstWhole)).put("region360x300", diffJson(againstRegion)))
        .put("candidateExceedsReferenceRepeat", againstWhole.over20 > repeatWhole.over20)
        .put("ink", JSONObject()
            .put("composeParentExact", bounds(composeA, parentColor, 0))
            .put("composeChildExact", bounds(composeA, childColor, 0))
            .put("viewParentExact", bounds(viewA, parentColor, 0))
            .put("viewChildExact", bounds(viewA, childColor, 0))
            .put("composeParentWithin8", bounds(composeA, parentColor, 8))
            .put("composeChildWithin8", bounds(composeA, childColor, 8))
            .put("viewParentWithin8", bounds(viewA, parentColor, 8))
            .put("viewChildWithin8", bounds(viewA, childColor, 8)))
        .put("sample", JSONObject()
            .put("expectedChildCenter", JSONArray(listOf(cx, cy)))
            .put("composeChildCenter", sample(composeA, cx, cy))
            .put("viewChildCenter", sample(viewA, cx, cy))
            .put("expectedParentInterior", JSONArray(listOf(px, py)))
            .put("composeParentInterior", sample(composeA, px, py))
            .put("viewParentInterior", sample(viewA, px, py)))
        .put("parentLocalVisual", expected)
        .put("layout", JSONObject()
            .put("compose", composeMeta.getJSONObject("layout"))
            .put("view", viewMeta.getJSONObject("layout"))
            .put("viewClipChildren", viewMeta.getBoolean("clipChildren")))
}

private fun nonblank(bitmap: Bitmap): Int {
    val pixels = pixels(bitmap)
    var count = 0
    for (pixel in pixels) {
        if (AndroidColor.red(pixel) < 250 || AndroidColor.green(pixel) < 250 || AndroidColor.blue(pixel) < 250) count += 1
    }
    return count
}

private fun compare(left: Bitmap, right: Bitmap, region: IntArray?): DiffCount {
    val limit = DiffCount()
    val width = min(left.width, right.width)
    val height = min(left.height, right.height)
    var x0 = 0
    var y0 = 0
    var x1 = width
    var y1 = height
    if (region != null) {
        x0 = max(0, region[0])
        y0 = max(0, region[1])
        x1 = min(width, region[0] + region[2])
        y1 = min(height, region[1] + region[3])
    }
    limit.area = max(0, x1 - x0) * max(0, y1 - y0)
    val a = pixels(left)
    val b = pixels(right)
    for (y in y0 until y1) {
        for (x in x0 until x1) {
            val delta = channelDelta(a[y * left.width + x], b[y * right.width + x])
            if (delta > 0) limit.any += 1
            if (delta > 20) limit.over20 += 1
            if (delta > limit.maxDelta) limit.maxDelta = delta
        }
    }
    return limit
}

private fun channelDelta(left: Int, right: Int): Int = max(
    abs(AndroidColor.red(left) - AndroidColor.red(right)),
    max(abs(AndroidColor.green(left) - AndroidColor.green(right)), abs(AndroidColor.blue(left) - AndroidColor.blue(right))),
)

private fun diffJson(count: DiffCount) = JSONObject()
    .put("pixels", count.area)
    .put("deltaOver0", count.any)
    .put("deltaOver20", count.over20)
    .put("maxDelta", count.maxDelta)
    .put("ratioOver20", if (count.area == 0) 1.0 else count.over20.toDouble() / count.area.toDouble())

private fun bounds(bitmap: Bitmap, color: Int, limit: Int): JSONObject {
    val pixels = pixels(bitmap)
    var minX = bitmap.width
    var minY = bitmap.height
    var maxX = -1
    var maxY = -1
    var count = 0
    for (y in 0 until bitmap.height) {
        for (x in 0 until bitmap.width) {
            if (channelDelta(pixels[y * bitmap.width + x], color) <= limit) {
                count += 1
                minX = min(minX, x)
                minY = min(minY, y)
                maxX = max(maxX, x)
                maxY = max(maxY, y)
            }
        }
    }
    val rect = if (count == 0) JSONObject.NULL else rectJson(minX, minY, maxX - minX + 1, maxY - minY + 1)
    return JSONObject().put("count", count).put("rect", rect)
}

private fun sample(bitmap: Bitmap, x: Int, y: Int): JSONArray {
    if (x < 0 || y < 0 || x >= bitmap.width || y >= bitmap.height) return JSONArray()
    val pixel = bitmap.getPixel(x, y)
    return JSONArray(listOf(AndroidColor.red(pixel), AndroidColor.green(pixel), AndroidColor.blue(pixel)))
}

private fun pixels(bitmap: Bitmap): IntArray {
    val pixels = IntArray(bitmap.width * bitmap.height)
    bitmap.getPixels(pixels, 0, bitmap.width, 0, 0, bitmap.width, bitmap.height)
    return pixels
}

private fun writePng(bitmap: Bitmap, file: File) {
    file.parentFile?.mkdirs()
    FileOutputStream(file).use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
}

private fun writePlates(out: File, plates: List<PlateRow>) {
    val cellW = 220
    val cellH = 130
    val columns = 3
    for ((width, group) in plates.groupBy { it.width }) {
        val ordered = group.sortedBy { it.label }
        val plateW = columns * cellW
        val plateH = ordered.size * cellH
        val plate = Bitmap.createBitmap(plateW, plateH, Bitmap.Config.ARGB_8888)
        plate.eraseColor(AndroidColor.WHITE)
        ordered.forEachIndexed { row, item ->
            blit(plate, crop(item.reference, cellW, cellH), 0, row * cellH)
            blit(plate, crop(item.candidate, cellW, cellH), cellW, row * cellH)
            blit(plate, deltaCrop(item.reference, item.candidate, cellW, cellH), 2 * cellW, row * cellH)
        }
        writePng(plate, File(out, "plate-$width.png"))
    }
}

private fun crop(bitmap: Bitmap, width: Int, height: Int): Bitmap {
    val cropW = min(width, bitmap.width)
    val cropH = min(height, bitmap.height)
    return Bitmap.createBitmap(bitmap, 0, 0, cropW, cropH)
}

private fun deltaCrop(left: Bitmap, right: Bitmap, width: Int, height: Int): Bitmap {
    val cropW = min(width, min(left.width, right.width))
    val cropH = min(height, min(left.height, right.height))
    val image = Bitmap.createBitmap(cropW, cropH, Bitmap.Config.ARGB_8888)
    for (y in 0 until cropH) {
        for (x in 0 until cropW) {
            val delta = channelDelta(left.getPixel(x, y), right.getPixel(x, y))
            image.setPixel(x, y, when {
                delta > 20 -> AndroidColor.rgb(196, 32, 42)
                delta > 0 -> AndroidColor.rgb(176, 176, 255)
                else -> AndroidColor.WHITE
            })
        }
    }
    return image
}

private fun blit(dest: Bitmap, source: Bitmap, left: Int, top: Int) {
    val canvas = Canvas(dest)
    canvas.drawBitmap(source, left.toFloat(), top.toFloat(), null)
}
