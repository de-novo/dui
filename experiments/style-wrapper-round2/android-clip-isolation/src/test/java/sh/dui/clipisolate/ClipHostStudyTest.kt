package sh.dui.clipisolate

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import java.io.File
import kotlin.math.max
import kotlin.math.min
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33])
class ClipHostStudyTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun study() {
        val out = File(System.getProperty("clip.out") ?: "evidence")
        out.mkdirs()
        val planFile = File(System.getProperty("clip.plan") ?: "plan/clip-plan.json")
        val report = JSONObject()
        val casesOut = JSONArray()
        report.put("cases", casesOut)
        try {
            val planHash = sha256(planFile)
            if (planHash != FROZEN_PLAN_SHA) throw IllegalStateException("frozen plan hash $planHash")
            val document = JSONObject(planFile.readText())
            report.put("planSha256", planHash)
            report.put("oracle", oracle())
            report.put("nativeProbe", nativeProbe(out))
            report.put("compositor", compositorAttempt())
            report.put(
                "classpath",
                JSONObject()
                    .put("recyclerView", loadable("androidx.recyclerview.widget.RecyclerView"))
                    .put("navController", loadable("androidx.navigation.NavController"))
                    .put("material3Button", loadable("androidx.compose.material3.Button"))
                    .put("composeUi", loadable("androidx.compose.ui.Modifier"))
                    .put("foundation", loadable("androidx.compose.foundation.layout.BoxKt"))
                    .put("canvasClipRect", true),
            )
            val holder = Holder()
            composeRule.setContent { Stage(holder) }
            val plates = mutableListOf<Plate>()
            val cases = document.getJSONArray("cases")
            for (index in 0 until cases.length()) {
                val model = clipModel(cases.getJSONObject(index))
                checkFrozen(model)
                if (!model.pixels) {
                    casesOut.put(opaqueControl(model))
                    continue
                }
                val viewports = document.getJSONArray("viewports")
                for (viewportIndex in 0 until viewports.length()) {
                    val viewport = viewports.getJSONObject(viewportIndex)
                    val width = viewport.getInt("width")
                    val height = viewport.getInt("height")
                    casesOut.put(measureCase(out, plates, holder, model, width, height))
                }
            }
            writePlates(out, "plate-clip", plates)
            report.put("decision", decide(casesOut))
            report.put("status", "recorded")
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("clip-isolate status=${report.optString("status")} cases=${casesOut.length()}")
        }
    }

    private fun measureCase(
        out: File,
        plates: MutableList<Plate>,
        holder: Holder,
        model: ClipModel,
        width: Int,
        height: Int,
    ): JSONObject {
        val compose = mutableMapOf<String, Bitmap>()
        val composeMeta = JSONObject()
        holder.clip = model
        holder.logicalW = width
        holder.logicalH = height
        for (pass in arrayOf("a", "b")) {
            holder.placed.clear()
            holder.tick += 1
            composeRule.waitForIdle()
            val (bitmap, kind) = captureCompose(width, height)
            compose[pass] = bitmap
            writePng(bitmap, File(out, "clip-compose-${model.id}-$width-$pass.png"))
            composeMeta.put(pass, JSONObject().put("kind", kind).put("placed", placedJson(holder.placed)).put("nonblank", nonblank(bitmap)))
        }
        val modeBitmaps = mutableMapOf<String, Bitmap>()
        val modes = JSONObject()
        for (arm in ARMS) {
            val passes = JSONObject()
            for (pass in arrayOf("a", "b")) {
                val drawn = drawArm(model, arm, width, height)
                if (pass == "a") modeBitmaps[arm] = drawn.bitmap
                writePng(drawn.bitmap, File(out, "clip-$arm-${model.id}-$width-$pass.png"))
                passes.put(pass, drawn.meta.put("nonblank", nonblank(drawn.bitmap)).put("width", drawn.bitmap.width).put("height", drawn.bitmap.height))
            }
            modes.put(arm, passes)
        }
        val repeat = compare(compose.getValue("a"), compose.getValue("b"))
        val childColor = androidColor(model.child.color)
        val composeInk = countColor(compose.getValue("a"), childColor)
        val scores = JSONObject()
        val regions = JSONObject()
        regions.put("compose", regionJson(compose.getValue("a"), model, childColor))
        for (arm in ARMS) {
            val bitmap = modeBitmaps.getValue(arm)
            val against = compare(compose.getValue("a"), bitmap)
            val ownRepeat = compare(bitmap, drawArm(model, arm, width, height).bitmap)
            val ink = countColor(bitmap, childColor)
            scores.put(
                arm,
                JSONObject()
                    .put("againstCompose", diffJson(against))
                    .put("ownRepeat", diffJson(ownRepeat))
                    .put("withinComposeRepeat", withinRepeat(against, repeat))
                    .put("childInk", ink)
                    .put("inkLoss", max(0, composeInk - ink))
                    .put("inkExtra", max(0, ink - composeInk))
                    .put("layoutMatchesFrozen", layoutMatches(modes.getJSONObject(arm).getJSONObject("a"), model)),
            )
            regions.put(arm, regionJson(bitmap, model, childColor))
        }
        val entry = JSONObject()
            .put("id", model.id)
            .put("width", width)
            .put("height", height)
            .put("compose", composeMeta)
            .put("composeChildInk", composeInk)
            .put("referenceRepeat", diffJson(repeat))
            .put("modes", modes)
            .put("scores", scores)
            .put("regions", regions)
            .put("samples", samples(model, compose.getValue("a"), modeBitmaps))
            .put("frozenLayout", frozenLayout(model))
        plates.add(
            Plate(
                "${model.id}-$width",
                width,
                listOf(
                    "compose" to compose.getValue("a"),
                    "default" to modeBitmaps.getValue("default"),
                    "blanket" to modeBitmaps.getValue("blanket"),
                    "ownership" to modeBitmaps.getValue("ownership"),
                    "viewport" to modeBitmaps.getValue("viewport-host"),
                    "draw-child" to modeBitmaps.getValue("draw-child"),
                    "d-viewport" to deltaBitmap(compose.getValue("a"), modeBitmaps.getValue("viewport-host"), 240, 160),
                    "d-draw" to deltaBitmap(compose.getValue("a"), modeBitmaps.getValue("draw-child"), 240, 160),
                ),
            ),
        )
        return entry
    }

    private fun opaqueControl(model: ClipModel): JSONObject {
        val activity = composeRule.activity
        val density = activity.resources.displayMetrics.density
        val ownership = buildArm(activity, model, "ownership", density)
        val hosted = buildArm(activity, model, "viewport-host", density)
        val frame = ownership.meta.getJSONArray("owned").getJSONObject(0)
        return JSONObject()
            .put("id", model.id)
            .put("candidate", false)
            .put("reason", "opaque clip stays unresolved; target pixels are not a candidate")
            .put("ownershipClipChildren", frame.getBoolean("clipChildren"))
            .put("ownershipLeftFrameworkDefault", frame.getBoolean("clipChildren") && frame.getString("childClip") == "unresolved")
            .put("viewportExplicitClip", hosted.meta.getJSONArray("owned").getJSONObject(0).getString("explicitClip"))
            .put("viewportHostClipChildren", hosted.meta.getJSONArray("owned").getJSONObject(0).getBoolean("clipChildren"))
            .put("viewportRootClipAssigned", hosted.meta.getBoolean("rootClipAssigned"))
            .put("viewportRootClipChildren", hosted.meta.getBoolean("rootClipChildren"))
            .put("pixels", false)
    }

    private fun drawArm(model: ClipModel, arm: String, logicalW: Int, logicalH: Int): Drawn {
        val activity = composeRule.activity
        val density = activity.resources.displayMetrics.density
        val built = buildArm(activity, model, arm, density)
        val bitmap = render(built.root, px(logicalW.toDouble(), density), px(logicalH.toDouble(), density))
        val layout = JSONObject()
        for ((role, view) in built.frames) layout.put(role, rectJson(relativeTo(built.root, view)))
        layout.put("child", rectJson(relativeTo(built.root, built.badge)))
        built.meta.put("layout", layout).put("density", density.toDouble())
        return Drawn(bitmap, built.meta)
    }

    private fun captureCompose(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
        val density = composeRule.density.density
        val widthPx = px(expectedW.toDouble(), density)
        val heightPx = px(expectedH.toDouble(), density)
        return try {
            val image = composeRule.onRoot().captureToImage().asAndroidBitmap().copy(Bitmap.Config.ARGB_8888, false)
            if (image.width == widthPx && image.height == heightPx) image to "compose-captureToImage"
            else drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-capture-${image.width}x${image.height}"
        } catch (thrown: Throwable) {
            drawComposeContent(widthPx, heightPx) to "compose-view-draw-after-${thrown.javaClass.simpleName}"
        }
    }

    private fun drawComposeContent(widthPx: Int, heightPx: Int): Bitmap {
        val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
        val composeView = content.getChildAt(0)
        val widthSpec = android.view.View.MeasureSpec.makeMeasureSpec(widthPx, android.view.View.MeasureSpec.EXACTLY)
        val heightSpec = android.view.View.MeasureSpec.makeMeasureSpec(heightPx, android.view.View.MeasureSpec.EXACTLY)
        composeView.measure(widthSpec, heightSpec)
        composeView.layout(0, 0, widthPx, heightPx)
        composeRule.waitForIdle()
        val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(AndroidColor.WHITE)
        composeView.draw(canvas)
        return bitmap
    }
}

private class Drawn(val bitmap: Bitmap, val meta: JSONObject)

private val ARMS = arrayOf("default", "blanket", "ownership", "viewport-host", "draw-child")
private const val FROZEN_PLAN_SHA = "4e031bd89e253ae426f6fbd4ed5dc75f1195f56b3a8947ba7b4d239ffa28b256"

private fun checkFrozen(model: ClipModel) {
    when (model.id) {
        "positive", "negative-origin" -> {
            if (model.layers.single().childClip != "visible") throw IllegalStateException(model.id)
        }
        "nested-mixed" -> {
            if (model.layers[0].childClip != "bounds" || model.layers[1].childClip != "visible") {
                throw IllegalStateException("nested clips drifted")
            }
        }
        "opaque-unresolved" -> if (model.layers.single().childClip != "unresolved") throw IllegalStateException("opaque")
    }
}

private fun clipModel(item: JSONObject): ClipModel {
    val layersJson = item.getJSONArray("layers")
    val layers = mutableListOf<LayerSpec>()
    for (index in 0 until layersJson.length()) {
        val layer = layersJson.getJSONObject(index)
        layers.add(LayerSpec(layer.getString("role"), layer.getString("childClip"), boxSpec(layer.getJSONObject("rect"))))
    }
    return ClipModel(item.getString("id"), item.getBoolean("pixels"), layers, boxSpec(item.getJSONObject("child")))
}

private fun boxSpec(value: JSONObject) = BoxSpec(
    value.getDouble("x"),
    value.getDouble("y"),
    value.getDouble("width"),
    value.getDouble("height"),
    value.getString("color"),
)

private fun placedJson(placed: Map<String, IntArray>): JSONObject {
    val json = JSONObject()
    for ((name, rect) in placed) json.put(name, rectJson(rect))
    return json
}

private fun nonblank(bitmap: Bitmap): Int {
    val values = pixels(bitmap)
    var count = 0
    for (pixel in values) {
        if (AndroidColor.red(pixel) < 250 || AndroidColor.green(pixel) < 250 || AndroidColor.blue(pixel) < 250) count += 1
    }
    return count
}

private fun frozenRects(model: ClipModel, density: Float = 1f): Map<String, IntArray> {
    val rects = linkedMapOf<String, IntArray>()
    var x = 0.0
    var y = 0.0
    for (layer in model.layers) {
        x += layer.rect.x
        y += layer.rect.y
        rects[layer.role] = intArrayOf(px(x, density), px(y, density), px(layer.rect.width, density), px(layer.rect.height, density))
    }
    rects["child"] = intArrayOf(px(x + model.child.x, density), px(y + model.child.y, density), px(model.child.width, density), px(model.child.height, density))
    return rects
}

private fun frozenLayout(model: ClipModel): JSONObject {
    val json = JSONObject()
    for ((name, rect) in frozenRects(model)) json.put(name, rectJson(rect))
    return json
}

private fun layoutMatches(pass: JSONObject, model: ClipModel): Boolean {
    val density = pass.getDouble("density").toFloat()
    val layout = pass.getJSONObject("layout")
    val expected = frozenRects(model, density)
    for ((name, rect) in expected) {
        if (!layout.has(name)) return false
        val actual = layout.getJSONObject(name)
        val got = intArrayOf(actual.getInt("x"), actual.getInt("y"), actual.getInt("width"), actual.getInt("height"))
        if (!sameRect(rect, got)) return false
    }
    return true
}

private fun regionJson(bitmap: Bitmap, model: ClipModel, color: Int): JSONObject {
    val frozen = frozenRects(model)
    val child = frozen.getValue("child")
    val json = JSONObject().put("childInk", countColor(bitmap, color))
    if (model.layers.size == 1) {
        val parent = frozen.getValue(model.layers[0].role)
        json.put("insideParent", countColorWhere(bitmap, color) { x, y -> insideRect(x, y, parent) })
        json.put("outsideParent", countColorWhere(bitmap, color) { x, y -> insideRect(x, y, child) && !insideRect(x, y, parent) })
    } else {
        val ancestor = frozen.getValue("ancestor")
        val inner = frozen.getValue("inner")
        json.put("outsideAncestor", countColorOutside(bitmap, color, ancestor))
        json.put("insideAncestorOutsideInner", countColorWhere(bitmap, color) { x, y -> insideRect(x, y, ancestor) && !insideRect(x, y, inner) })
        json.put("insideInner", countColorWhere(bitmap, color) { x, y -> insideRect(x, y, inner) })
    }
    return json
}

private fun samples(model: ClipModel, compose: Bitmap, modes: Map<String, Bitmap>): JSONObject {
    val frozen = frozenRects(model)
    val child = frozen.getValue("child")
    val samples = JSONObject()
    samples.put("childCenter", sampleSet(compose, modes, child[0] + child[2] / 2, child[1] + child[3] / 2))
    if (model.layers.size == 1) {
        val parent = frozen.getValue(model.layers[0].role)
        val overlap = intersectionOrigin(parent, child)
        if (overlap != null) samples.put("parentChildOverlap", sampleSet(compose, modes, overlap[0], overlap[1]))
        val outside = intArrayOf(child[0] + 2, child[1] + child[3] / 2)
        if (!insideRect(outside[0], outside[1], parent)) samples.put("outsideParent", sampleSet(compose, modes, outside[0], outside[1]))
    } else {
        val ancestor = frozen.getValue("ancestor")
        val inner = frozen.getValue("inner")
        samples.put("outsideAncestor", sampleSet(compose, modes, child[0] + 2, child[1] + child[3] / 2))
        samples.put("insideAncestorOutsideInner", sampleSet(compose, modes, ancestor[0] + 6, child[1] + child[3] / 2))
        val overlap = intersectionOrigin(inner, child)
        if (overlap != null) samples.put("innerChildOverlap", sampleSet(compose, modes, overlap[0], overlap[1]))
    }
    return samples
}

private fun intersectionOrigin(container: IntArray, child: IntArray): IntArray? {
    val left = max(container[0], child[0])
    val top = max(container[1], child[1])
    val right = min(container[0] + container[2], child[0] + child[2])
    val bottom = min(container[1] + container[3], child[1] + child[3])
    if (right <= left || bottom <= top) return null
    return intArrayOf(left, top)
}

private fun sampleSet(compose: Bitmap, modes: Map<String, Bitmap>, x: Int, y: Int): JSONObject {
    val json = JSONObject().put("compose", sample(compose, x, y))
    for (arm in ARMS) json.put(arm, sample(modes.getValue(arm), x, y))
    return json
}

private fun decide(cases: JSONArray): JSONObject {
    val pixelCases = (0 until cases.length()).map { cases.getJSONObject(it) }.filter { it.optBoolean("pixels", true) && it.has("scores") }
    val candidates = arrayOf("viewport-host", "draw-child")
    val matching = JSONArray()
    val rejected = JSONObject()
    for (arm in candidates) {
        val reasons = JSONArray()
        for (entry in pixelCases) {
            val score = entry.getJSONObject("scores").getJSONObject(arm)
            val pass = entry.getJSONObject("modes").getJSONObject(arm).getJSONObject("a")
            val loss = score.getInt("inkLoss")
            val extra = score.getInt("inkExtra")
            if (!score.getBoolean("withinComposeRepeat")) reasons.put("${entry.getString("id")}@${entry.getInt("width")} deltaOver20 outside compose repeat")
            if (loss != 0 || extra != 0) reasons.put("${entry.getString("id")}@${entry.getInt("width")} inkLoss=$loss inkExtra=$extra")
            if (!score.getBoolean("layoutMatchesFrozen")) reasons.put("${entry.getString("id")}@${entry.getInt("width")} layout moved")
            if (pass.getBoolean("rootClipAssigned") || !pass.getBoolean("rootClipChildren")) {
                reasons.put("${entry.getString("id")}@${entry.getInt("width")} external root clip was disabled")
            }
            if (!regionsMatch(entry, arm)) reasons.put("${entry.getString("id")}@${entry.getInt("width")} region ink disagrees")
        }
        if (reasons.length() == 0) matching.put(arm) else rejected.put(arm, reasons)
    }
    val selected = when (matching.length()) {
        0 -> JSONObject.NULL
        1 -> matching.getString(0)
        else -> "tie"
    }
    return JSONObject()
        .put("matching", matching)
        .put("rejected", rejected)
        .put("selected", selected)
        .put(
            "rule",
            "A candidate matches only when every pixel case at both viewports keeps frozen layout, " +
                "root clipChildren stays at the framework default, child ink equals the independent Compose ink, " +
                "nested inside/outside counts equal Compose, and deltaOver20 is within the Compose repeat. " +
                "default, blanket, and ownership are controls. A tie records both. Lost ink is not success.",
        )
}

private fun regionsMatch(entry: JSONObject, arm: String): Boolean {
    val compose = entry.getJSONObject("regions").getJSONObject("compose")
    val candidate = entry.getJSONObject("regions").getJSONObject(arm)
    val keys = compose.keys()
    while (keys.hasNext()) {
        val key = keys.next()
        if (compose.getInt(key) != candidate.getInt(key)) return false
    }
    return true
}
