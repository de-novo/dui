package sh.dui.round2

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.Paint
import android.graphics.drawable.ColorDrawable
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.ComponentActivity
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import java.io.File
import kotlin.math.abs
import kotlin.math.roundToInt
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
class Round2Test {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun round2() {
        val out = File(System.getProperty("round2.out") ?: "evidence")
        out.mkdirs()
        val report = JSONObject()
        val clipRows = JSONArray()
        val rowRows = JSONArray()
        report.put("clip", clipRows)
        report.put("rows", rowRows)
        try {
            report.put("oracle", oracle())
            report.put("nativeProbe", nativeProbe(out))
            report.put("compositor", compositorAttempt())
            report.put(
                "classpath",
                JSONObject()
                    .put("recyclerView", loadable("androidx.recyclerview.widget.RecyclerView"))
                    .put("navController", loadable("androidx.navigation.NavController"))
                    .put("material3Button", loadable("androidx.compose.material3.Button")),
            )
            val holder = Holder()
            val mark = markBitmap()
            writePng(mark, File(out, "mark.png"))
            holder.mark = mark.asImageBitmap()
            composeRule.setContent { Stage(holder) }
            clipStudy(out, report, clipRows, holder)
            rowStudy(out, report, rowRows, holder, mark)
            report.put("status", "recorded")
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("round2 status=${report.optString("status")} clip=${clipRows.length()} rows=${rowRows.length()}")
        }
    }
}

private fun Round2Test.clipStudy(out: File, report: JSONObject, rows: JSONArray, holder: Holder) {
    val document = JSONObject(File(System.getProperty("round2.clip") ?: "evidence/clip-plan.json").readText())
    report.put("clipPolicy", document.getString("policy"))
    val plates = mutableListOf<Plate>()
    val cases = document.getJSONArray("cases")
    for (index in 0 until cases.length()) {
        val item = cases.getJSONObject(index)
        val model = clipModel(item)
        if (!model.pixels) {
            val drawn = drawClip(model, "ownership", 390, 844)
            val frame = drawn.meta.getJSONArray("owned").getJSONObject(0)
            rows.put(
                JSONObject()
                    .put("id", model.id)
                    .put("candidate", false)
                    .put("reason", "opaque clip stays unresolved; target pixels are not a candidate")
                    .put("childClip", frame.getString("childClip"))
                    .put("ownershipClipChildren", frame.getBoolean("clipChildren"))
                    .put("ownershipLeftFrameworkDefault", frame.getBoolean("clipChildren") && frame.getString("childClip") == "unresolved"),
            )
            continue
        }
        val viewports = document.getJSONArray("viewports")
        for (viewportIndex in 0 until viewports.length()) {
            val viewport = viewports.getJSONObject(viewportIndex)
            val width = viewport.getInt("width")
            val height = viewport.getInt("height")
            val compose = mutableMapOf<String, Bitmap>()
            val composeMeta = JSONObject()
            holder.scene = "clip"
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
            val modes = JSONObject()
            val modeBitmaps = mutableMapOf<String, Bitmap>()
            for (mode in arrayOf("default", "blanket", "ownership")) {
                val passes = JSONObject()
                for (pass in arrayOf("a", "b")) {
                    val drawn = drawClip(model, mode, width, height)
                    if (pass == "a") modeBitmaps[mode] = drawn.bitmap
                    writePng(drawn.bitmap, File(out, "clip-$mode-${model.id}-$width-$pass.png"))
                    passes.put(pass, drawn.meta.put("nonblank", nonblank(drawn.bitmap)))
                }
                modes.put(mode, passes)
            }
            val repeat = compare(compose.getValue("a"), compose.getValue("b"))
            val scores = JSONObject()
            for (mode in arrayOf("default", "blanket", "ownership")) {
                val against = compare(compose.getValue("a"), modeBitmaps.getValue(mode))
                val repeatMode = compare(modeBitmaps.getValue(mode), drawClip(model, mode, width, height).bitmap)
                scores.put(
                    mode,
                    JSONObject()
                        .put("againstCompose", diffJson(against))
                        .put("withinComposeRepeat", withinRepeat(against, repeat))
                        .put("childInk", countColor(modeBitmaps.getValue(mode), androidColor(model.child.color))),
                )
                if (mode != "ownership") repeatMode.area = repeatMode.area
            }
            val composeInk = countColor(compose.getValue("a"), androidColor(model.child.color))
            val entry = JSONObject()
                .put("id", model.id)
                .put("width", width)
                .put("height", height)
                .put("candidate", "ownership")
                .put("compose", composeMeta)
                .put("modes", modes)
                .put("referenceRepeat", diffJson(repeat))
                .put("composeChildInk", composeInk)
                .put("scores", scores)
                .put("samples", clipSamples(model, compose.getValue("a"), modeBitmaps))
            if (model.layers.size > 1) {
                val ancestor = model.layers.first().rect
                val ancestorPx = intArrayOf(
                    px(ancestor.x, 1f),
                    px(ancestor.y, 1f),
                    px(ancestor.width, 1f),
                    px(ancestor.height, 1f),
                )
                val childColor = androidColor(model.child.color)
                entry.put(
                    "childInkOutsideAncestor",
                    JSONObject()
                        .put("compose", countColorOutside(compose.getValue("a"), childColor, ancestorPx))
                        .put("default", countColorOutside(modeBitmaps.getValue("default"), childColor, ancestorPx))
                        .put("blanket", countColorOutside(modeBitmaps.getValue("blanket"), childColor, ancestorPx))
                        .put("ownership", countColorOutside(modeBitmaps.getValue("ownership"), childColor, ancestorPx)),
                )
            }
            rows.put(entry)
            plates.add(
                Plate(
                    "${model.id}-$width",
                    width,
                    listOf(
                        "compose" to compose.getValue("a"),
                        "default" to modeBitmaps.getValue("default"),
                        "blanket" to modeBitmaps.getValue("blanket"),
                        "ownership" to modeBitmaps.getValue("ownership"),
                        "delta" to deltaBitmap(compose.getValue("a"), modeBitmaps.getValue("ownership"), 220, 130),
                    ),
                ),
            )
        }
    }
    writePlates(out, "plate-clip", plates)
    File(out, "results.json").writeText(report.toString(2) + "\n")
}

private fun clipSamples(model: ClipModel, compose: Bitmap, modes: Map<String, Bitmap>): JSONObject {
    val child = childRoot(model)
    val samples = JSONObject()
    val center = intArrayOf(child[0] + px(model.child.width / 2.0, 1f), child[1] + px(model.child.height / 2.0, 1f))
    samples.put("childCenter", sampleSet(compose, modes, center[0], center[1]))
    if (model.layers.size == 1) {
        val parent = model.layers.first().rect
        val outsideParent = intArrayOf(child[0] + px(2.0, 1f), child[1] + px(model.child.height / 2.0, 1f))
        val parentLeft = px(parent.x, 1f)
        if (outsideParent[0] < parentLeft) samples.put("outsideParent", sampleSet(compose, modes, outsideParent[0], outsideParent[1]))
    } else {
        val outside = intArrayOf(child[0] + px(2.0, 1f), child[1] + px(model.child.height / 2.0, 1f))
        val band = intArrayOf(px(model.layers.first().rect.x + 6, 1f), child[1] + px(model.child.height / 2.0, 1f))
        samples.put("outsideAncestor", sampleSet(compose, modes, outside[0], outside[1]))
        samples.put("insideAncestorOutsideInner", sampleSet(compose, modes, band[0], band[1]))
    }
    return samples
}

private fun sampleSet(compose: Bitmap, modes: Map<String, Bitmap>, x: Int, y: Int) = JSONObject()
    .put("compose", sample(compose, x, y))
    .put("default", sample(modes.getValue("default"), x, y))
    .put("blanket", sample(modes.getValue("blanket"), x, y))
    .put("ownership", sample(modes.getValue("ownership"), x, y))

private fun childRoot(model: ClipModel): IntArray {
    var x = 0.0
    var y = 0.0
    for (layer in model.layers) {
        x += layer.rect.x
        y += layer.rect.y
    }
    return intArrayOf(px(x + model.child.x, 1f), px(y + model.child.y, 1f))
}

private data class Drawn(val bitmap: Bitmap, val meta: JSONObject)

private fun Round2Test.drawClip(model: ClipModel, mode: String, logicalW: Int, logicalH: Int): Drawn {
    val activity = composeRule.activity
    val density = activity.resources.displayMetrics.density
    val root = FrameLayout(activity)
    root.setBackgroundColor(AndroidColor.WHITE)
    if (mode == "blanket") root.clipChildren = false
    var parent: ViewGroup = root
    val owned = JSONArray()
    val frames = linkedMapOf<String, View>()
    for (layer in model.layers) {
        val frame = FrameLayout(activity)
        frame.setBackgroundColor(androidColor(layer.rect.color))
        applyOwnedClip(frame, layer.childClip, mode)
        frame.addTo(parent, layer.rect, density)
        owned.put(
            JSONObject()
                .put("role", layer.role)
                .put("childClip", layer.childClip)
                .put("clipChildren", frame.clipChildren)
                .put("applied", mode != "default" && (mode == "blanket" || layer.childClip != "unresolved")),
        )
        frames[layer.role] = frame
        parent = frame
    }
    val badge = View(activity)
    badge.setBackgroundColor(androidColor(model.child.color))
    badge.addTo(parent, model.child, density)
    val bitmap = render(root, px(logicalW.toDouble(), density), px(logicalH.toDouble(), density))
    val layout = JSONObject()
    for ((role, view) in frames) layout.put(role, rectJson(relativeTo(root, view)))
    layout.put("child", rectJson(relativeTo(root, badge)))
    return Drawn(
        bitmap,
        JSONObject()
            .put("kind", "view-canvas-draw")
            .put("mode", mode)
            .put("rootClipChildren", root.clipChildren)
            .put("owned", owned)
            .put("layout", layout)
            .put("density", density.toDouble()),
    )
}

private fun applyOwnedClip(frame: FrameLayout, childClip: String, mode: String) {
    when (mode) {
        "blanket" -> frame.clipChildren = false
        "ownership" -> when (childClip) {
            "visible" -> frame.clipChildren = false
            "bounds" -> frame.clipChildren = true
            else -> Unit
        }
    }
}

private fun View.addTo(parent: ViewGroup, box: BoxSpec, density: Float) {
    val params = FrameLayout.LayoutParams(px(box.width, density), px(box.height, density))
    params.leftMargin = px(box.x, density)
    params.topMargin = px(box.y, density)
    params.gravity = Gravity.TOP or Gravity.START
    parent.addView(this, params)
}

private fun Round2Test.rowStudy(out: File, report: JSONObject, rows: JSONArray, holder: Holder, mark: Bitmap) {
    val document = JSONObject(File(System.getProperty("round2.rows") ?: "evidence/rows-plan.json").readText())
    val plates = mutableListOf<Plate>()
    val planned = document.getJSONArray("rows")
    val classpath = report.getJSONObject("classpath")
    for (index in 0 until planned.length()) {
        val item = planned.getJSONObject(index)
        val id = item.getString("id")
        val operation = item.getJSONObject("plan").getString("operation")
        val blocker = rowBlocker(id, operation, classpath)
        if (blocker != null && id == "navigation.destination") {
            rows.put(blocked(item, blocker))
            continue
        }
        val viewports = document.getJSONArray("viewports")
        val widthNotes = JSONArray()
        for (viewportIndex in 0 until viewports.length()) {
            val viewport = viewports.getJSONObject(viewportIndex)
            val width = viewport.getInt("width")
            val height = viewport.getInt("height")
            val positive = renderRow(holder, mark, id, operation, false, width, height, blocker)
            val repeatCompose = renderRow(holder, mark, id, operation, false, width, height, blocker)
            val negative = renderRow(holder, mark, id, operation, true, width, height, blocker)
            val composeA = positive.compose
            val composeB = repeatCompose.compose
            if (composeA != null) writePng(composeA, File(out, "row-compose-$id-$width-a.png"))
            if (composeB != null) writePng(composeB, File(out, "row-compose-$id-$width-b.png"))
            if (positive.view != null) writePng(positive.view, File(out, "row-view-$id-$width-a.png"))
            if (repeatCompose.view != null) writePng(repeatCompose.view, File(out, "row-view-$id-$width-b.png"))
            if (negative.compose != null) writePng(negative.compose, File(out, "row-compose-$id-$width-negative.png"))
            if (negative.view != null) writePng(negative.view, File(out, "row-view-$id-$width-negative.png"))
            val repeat = if (composeA != null && composeB != null) diffJson(compare(composeA, composeB)) else JSONObject.NULL
            val against = if (composeA != null && positive.view != null) diffJson(compare(composeA, positive.view)) else JSONObject.NULL
            val within = if (composeA != null && composeB != null && positive.view != null) {
                withinRepeat(compare(composeA, positive.view), compare(composeA, composeB))
            } else {
                JSONObject.NULL
            }
            widthNotes.put(
                JSONObject()
                    .put("width", width)
                    .put("height", height)
                    .put("composeKind", positive.composeKind)
                    .put("nonblank", JSONObject()
                        .put("compose", composeA?.let { nonblank(it) } ?: JSONObject.NULL)
                        .put("view", positive.view?.let { nonblank(it) } ?: JSONObject.NULL)
                        .put("composeRepeat", composeB?.let { nonblank(it) } ?: JSONObject.NULL)
                        .put("negativeCompose", negative.compose?.let { nonblank(it) } ?: JSONObject.NULL))
                    .put("referenceRepeat", repeat)
                    .put("viewAgainstCompose", against)
                    .put("visualWithinRepeat", within)
                    .put("positive", positive.semantic)
                    .put("negative", negative.semantic)
                    .put("candidate", positive.candidate && within == true),
            )
            if (composeA != null && positive.view != null) {
                plates.add(
                    Plate(
                        "$id-$width",
                        width,
                        listOf(
                            "compose" to composeA,
                            "view" to positive.view,
                            "delta" to deltaBitmap(composeA, positive.view, 220, 130),
                        ),
                    ),
                )
            }
        }
        rows.put(
            JSONObject()
                .put("id", id)
                .put("operation", operation)
                .put("assertion", item.getString("assertion"))
                .put("negativeTwin", item.getString("negative"))
                .put("source", item.getJSONObject("fact").getJSONObject("source"))
                .put("consumed", item.getJSONObject("plan").getJSONObject("fields"))
                .put("loss", item.getJSONObject("plan").getJSONArray("diagnostics"))
                .put("blocker", blocker ?: JSONObject.NULL)
                .put("viewports", widthNotes),
        )
    }
    writePlates(out, "plate-rows", plates)
}

private fun blocked(item: JSONObject, blocker: String) = JSONObject()
    .put("id", item.getString("id"))
    .put("operation", item.getJSONObject("plan").getString("operation"))
    .put("assertion", item.getString("assertion"))
    .put("candidate", false)
    .put("blocker", blocker)
    .put("source", item.getJSONObject("fact").getJSONObject("source"))
    .put("consumed", item.getJSONObject("plan").getJSONObject("fields"))

private fun rowBlocker(id: String, operation: String, classpath: JSONObject): String? {
    if (operation == "navigate" || id == "navigation.destination") {
        return "androidx.navigation.NavController loadable=${classpath.getBoolean("navController")}. " +
            "navigation-compose is not in the prior Robolectric scratch, and this run did not resolve it. " +
            "No back stack was executed. A screenshot is not a destination or back-stack oracle."
    }
    if (operation == "adapter-items") {
        return "androidx.recyclerview.widget.RecyclerView loadable=${classpath.getBoolean("recyclerView")}. " +
            "The prior scratch has no recyclerview artifact, and this run did not add one. " +
            "Compose LazyColumn was measured. No adapter-items replay pixels were used as a candidate."
    }
    return null
}

private class RowShot(
    val compose: Bitmap?,
    val view: Bitmap?,
    val composeKind: String,
    val semantic: JSONObject,
    val candidate: Boolean,
)

private fun Round2Test.renderRow(
    holder: Holder,
    mark: Bitmap,
    id: String,
    operation: String,
    negative: Boolean,
    width: Int,
    height: Int,
    blocker: String?,
): RowShot {
    holder.scene = id
    holder.negative = negative
    holder.logicalW = width
    holder.logicalH = height
    holder.edit = if (id == "control.edit" && negative) "" else "Ada"
    holder.scroll = if (negative) 0 else 24
    holder.groupZ = if (negative) 0f else 2f
    holder.span = if (negative) 1 else 2
    holder.clicks = 0
    holder.placed.clear()
    holder.tick += 1
    composeRule.waitForIdle()
    val (bitmap, kind) = captureCompose(width, height)
    val placed = holder.placed.mapValues { it.value.copyOf() }
    val view = if (blocker != null && operation == "adapter-items") null else drawRow(id, operation, negative, width, height, mark)
    val semantic = JSONObject()
        .put("composePlaced", placedJson(placed))
        .put("view", view?.meta ?: JSONObject.NULL)
        .put("notes", rowNotes(id, classpathNotes(operation)))
    semantic.put("checks", checks(id, negative, placed, bitmap, view))
    val candidate = blocker == null && id != "control.action" && id != "control.edit" && id != "style.winner" && id != "style.default"
    return RowShot(bitmap, view?.bitmap, kind, semantic, candidate)
}

private fun classpathNotes(operation: String) = operation

private fun rowNotes(id: String, operation: String): JSONArray {
    val notes = JSONArray()
    when (id) {
        "layout.grid" -> notes.put("Compose reference is LazyVerticalGrid. foundation-layout 1.7.5 has no non-lazy Grid. Registry loss lazy-span-policy still applies.")
        "flow.inline" -> notes.put("The mark is a sibling box. A Spannable replacement span was not measured. Registry loss replacement-span.")
        "control.edit" -> notes.put("Compose reference is BasicTextField, not Material TextField. Decoration and IME were not exercised. Registry loss decoration-and-ime.")
        "control.action" -> notes.put("material3.Button loadable was recorded separately. Compose reference is a foundation clickable box, so touch-target enforcement is unmeasured. View side is android.widget.Button. Pixels are not a Material candidate.")
        "text.run" -> notes.put("Platform default font. Font scale and fallback were not swapped. Pixel agreement is not required for the wrap assertion.")
        "style.winner" -> notes.put("View background fills the view bounds. Modifier order has no View attribute sequence. Pixels are not a candidate for order.")
        "style.default" -> notes.put("View side resolves android.R.attr.colorBackground. That is not a CompositionLocal. Pixels are not a candidate.")
        "length.resolve" -> notes.put("Observed density is recorded. A second density or font scale was not configured, matching the prior harness.")
        "paint.order" -> notes.put("View order uses elevation on the software Canvas path. If the overlap sample misses, elevation ordering is unsupported on this oracle.")
        "list.items" -> notes.put("View adapter-items was not drawn. Compose placement is the only measurement.")
    }
    notes.put("viewOperation=$operation")
    return notes
}

private fun checks(id: String, negative: Boolean, placed: Map<String, IntArray>, compose: Bitmap, view: Drawn?): JSONObject {
    val result = JSONObject().put("negative", negative)
    fun rect(name: String) = placed[name]
    when (id) {
        "flow.block" -> {
            val a = rect("a")
            val b = rect("b")
            if (a != null && b != null) result.put("composeGap", b[1] - (a[1] + a[3]))
            view?.let { result.put("viewGap", gap(it, "a", "b")) }
        }
        "flow.inline" -> result.put("composeHasIcon", placed.containsKey("icon")).put("viewHasIcon", view?.meta?.optJSONObject("layout")?.has("icon") == true)
        "layout.axis" -> {
            result.put("composeIconRightOfLabel", rightOf(placed["label"], placed["icon"]))
            result.put("composeIconBelowLabel", below(placed["label"], placed["icon"]))
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                result.put("viewIconRightOfLabel", rightOf(jsonRect(layout, "label"), jsonRect(layout, "icon")))
                result.put("viewIconBelowLabel", below(jsonRect(layout, "label"), jsonRect(layout, "icon")))
            }
        }
        "layout.grid" -> {
            val span = placed["span"]
            val cell = placed["cell"]
            if (span != null && cell != null) result.put("composeSpanWider", span[2] >= cell[2] * 3 / 2).put("composeSpanWidth", span[2]).put("composeCellWidth", cell[2])
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                val viewSpan = jsonRect(layout, "span")
                val viewCell = jsonRect(layout, "cell")
                if (viewSpan != null && viewCell != null) result.put("viewSpanWider", viewSpan[2] >= viewCell[2] * 3 / 2).put("viewSpanWidth", viewSpan[2]).put("viewCellWidth", viewCell[2])
            }
        }
        "layout.overlay" -> {
            val parent = placed["parent"]
            val child = placed["child"]
            if (parent != null && child != null) result.put("composeChildDx", child[0] - parent[0]).put("composeChildDy", child[1] - parent[1])
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                val viewParent = jsonRect(layout, "parent")
                val viewChild = jsonRect(layout, "child")
                if (viewParent != null && viewChild != null) result.put("viewChildDx", viewChild[0] - viewParent[0]).put("viewChildDy", viewChild[1] - viewParent[1])
            }
        }
        "text.run" -> {
            placed["run"]?.let { result.put("composeHeight", it[3]).put("composeWidth", it[2]) }
            view?.let { jsonRect(it.meta.getJSONObject("layout"), "run")?.let { rect -> result.put("viewHeight", rect[3]).put("viewWidth", rect[2]) } }
        }
        "image.fit" -> {
            val image = placed["image"]
            if (image != null) {
                result.put("composeBounds", rectJson(image))
                result.put("composeLeftEdgeRed", near(compose, image[0] + 1, image[1] + 8, AndroidColor.RED))
            }
            view?.let {
                val bounds = jsonRect(it.meta.getJSONObject("layout"), "image")
                if (bounds != null) {
                    result.put("viewBounds", rectJson(bounds))
                    result.put("viewLeftEdgeRed", near(it.bitmap, bounds[0] + 1, bounds[1] + 8, AndroidColor.RED))
                }
                result.put("intrinsic", it.meta.optJSONObject("intrinsic"))
            }
        }
        "control.edit" -> result.put("viewText", view?.meta?.optString("text"))
        "control.action" -> view?.let { result.put("enabled", it.meta.optBoolean("enabled")).put("clicked", it.meta.optBoolean("clicked")).put("width", it.meta.optInt("width")).put("text", it.meta.optString("text")) }
        "list.items" -> result.put("composeKeys", JSONArray(placed.keys.toList())).put("viewDrawn", view != null)
        "scroll.axis" -> {
            val port = placed["port"]
            val outer = placed["outer"]
            if (port != null && outer != null) {
                result.put("composeLowerStripe", sample(compose, port[0] + 4, port[1] + 20))
                result.put("composeOverflow", sample(compose, port[0] + 66, port[1] + 8))
                result.put("outerRight", outer[0] + outer[2])
            }
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                val viewPort = jsonRect(layout, "port")
                if (viewPort != null) {
                    result.put("viewLowerStripe", sample(it.bitmap, viewPort[0] + 4, viewPort[1] + 20))
                    result.put("viewOverflow", sample(it.bitmap, viewPort[0] + 66, viewPort[1] + 8))
                }
            }
        }
        "style.winner" -> {
            val card = placed["card"]
            if (card != null) result.put("composeEdgeBurgundy", near(compose, card[0] + 2, card[1] + 2, androidColor("#921c36")))
            view?.let {
                val bounds = jsonRect(it.meta.getJSONObject("layout"), "card")
                if (bounds != null) result.put("viewEdgeBurgundy", near(it.bitmap, bounds[0] + 2, bounds[1] + 2, androidColor("#921c36")))
            }
        }
        "style.default" -> {
            val sibling = placed["sibling"]
            if (sibling != null) result.put("composeSibling", sample(compose, sibling[0] + 4, sibling[1] + 4))
            view?.let {
                val bounds = jsonRect(it.meta.getJSONObject("layout"), "sibling")
                if (bounds != null) result.put("viewSibling", sample(it.bitmap, bounds[0] + 4, bounds[1] + 4))
                result.put("resolvedTheme", it.meta.opt("resolvedTheme"))
            }
        }
        "length.resolve" -> {
            val parent = placed["parent"]
            val child = placed["child"]
            val dp = placed["dp"]
            if (parent != null && child != null) result.put("composeChildWidth", child[2]).put("composeParentWidth", parent[2])
            dp?.let { result.put("composeDpWidth", it[2]) }
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                jsonRect(layout, "child")?.let { rect -> result.put("viewChildWidth", rect[2]) }
                jsonRect(layout, "parent")?.let { rect -> result.put("viewParentWidth", rect[2]) }
                jsonRect(layout, "dp")?.let { rect -> result.put("viewDpWidth", rect[2]) }
                result.put("density", it.meta.optDouble("density"))
            }
        }
        "paint.order" -> {
            val inner = placed["inner"]
            val outer = placed["outer"]
            if (inner != null && outer != null) {
                val overlap = overlapCenter(inner, outer)
                if (overlap != null) result.put("composeOverlap", sample(compose, overlap[0], overlap[1]))
            }
            view?.let {
                val layout = it.meta.getJSONObject("layout")
                val viewInner = jsonRect(layout, "inner")
                val viewOuter = jsonRect(layout, "outer")
                if (viewInner != null && viewOuter != null) {
                    val overlap = overlapCenter(viewInner, viewOuter)
                    if (overlap != null) result.put("viewOverlap", sample(it.bitmap, overlap[0], overlap[1]))
                }
            }
        }
    }
    return result
}

private fun gap(drawn: Drawn, first: String, second: String): Any {
    val layout = drawn.meta.getJSONObject("layout")
    val a = jsonRect(layout, first) ?: return JSONObject.NULL
    val b = jsonRect(layout, second) ?: return JSONObject.NULL
    return b[1] - (a[1] + a[3])
}

private fun rightOf(label: IntArray?, icon: IntArray?) = label != null && icon != null && icon[0] + 1 >= label[0] + label[2] && icon[1] < label[1] + label[3]
private fun below(label: IntArray?, icon: IntArray?) = label != null && icon != null && icon[1] + 1 >= label[1] + label[3]

private fun overlapCenter(a: IntArray, b: IntArray): IntArray? {
    val left = maxOf(a[0], b[0])
    val top = maxOf(a[1], b[1])
    val right = minOf(a[0] + a[2], b[0] + b[2])
    val bottom = minOf(a[1] + a[3], b[1] + b[3])
    if (right - left < 2 || bottom - top < 2) return null
    return intArrayOf((left + right) / 2, (top + bottom) / 2)
}

private fun jsonRect(layout: JSONObject, name: String): IntArray? {
    if (!layout.has(name)) return null
    val rect = layout.getJSONObject(name)
    return intArrayOf(rect.getInt("x"), rect.getInt("y"), rect.getInt("width"), rect.getInt("height"))
}

private fun Round2Test.drawRow(id: String, operation: String, negative: Boolean, logicalW: Int, logicalH: Int, mark: Bitmap): Drawn? {
    val activity = composeRule.activity
    val density = activity.resources.displayMetrics.density
    val root = FrameLayout(activity)
    root.setBackgroundColor(AndroidColor.WHITE)
    val layout = JSONObject()
    val meta = JSONObject().put("operation", operation).put("density", density.toDouble()).put("layout", layout)
    val named = mutableMapOf<String, View>()
    when (operation) {
        "vertical-layout" -> {
            val column = LinearLayout(activity)
            column.orientation = LinearLayout.VERTICAL
            val a = colorBox(activity, "#921c36")
            val b = colorBox(activity, "#16745c")
            column.addView(a, LinearLayout.LayoutParams(px(80.0, density), px(20.0, density)))
            val second = LinearLayout.LayoutParams(px(60.0, density), px(20.0, density))
            second.topMargin = if (negative) 0 else px(12.0, density)
            column.addView(b, second)
            root.addView(column, frame(8.0, 8.0, LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT, density))
            named["a"] = a
            named["b"] = b
        }
        "styled-text" -> {
            val row = LinearLayout(activity)
            row.orientation = LinearLayout.HORIZONTAL
            val t1 = text(activity, "가 A ", 16f)
            val t2 = text(activity, " z", 16f)
            row.addView(t1)
            if (!negative) {
                val icon = colorBox(activity, "#921c36")
                row.addView(icon, LinearLayout.LayoutParams(px(12.0, density), px(12.0, density)))
                named["icon"] = icon
            }
            row.addView(t2)
            root.addView(row, frame(8.0, 8.0, LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT, density))
            named["t1"] = t1
            named["t2"] = t2
        }
        "linear-layout" -> {
            val row = LinearLayout(activity)
            row.orientation = if (negative) LinearLayout.VERTICAL else LinearLayout.HORIZONTAL
            val label = text(activity, "Flexible label under pressure wraps", 14f)
            val icon = colorBox(activity, "#921c36")
            val labelParams = LinearLayout.LayoutParams(if (negative) px(160.0, density) else 0, LinearLayout.LayoutParams.WRAP_CONTENT, if (negative) 0f else 1f)
            if (!negative) labelParams.marginEnd = px(8.0, density)
            row.addView(label, labelParams)
            row.addView(icon, LinearLayout.LayoutParams(px(24.0, density), px(24.0, density)))
            root.addView(row, frame(8.0, 8.0, px(160.0, density), LinearLayout.LayoutParams.WRAP_CONTENT, density))
            named["label"] = label
            named["icon"] = icon
        }
        "grid-layout" -> {
            val grid = GridLayout(activity)
            grid.columnCount = 2
            val span = colorBox(activity, "#921c36")
            val cell = colorBox(activity, "#16745c")
            val spanParams = GridLayout.LayoutParams(GridLayout.spec(0), GridLayout.spec(0, if (negative) 1 else 2))
            spanParams.width = px(if (negative) 54.0 else 108.0, density)
            spanParams.height = px(18.0, density)
            val cellParams = GridLayout.LayoutParams(GridLayout.spec(1), GridLayout.spec(if (negative) 1 else 0))
            cellParams.width = px(54.0, density)
            cellParams.height = px(18.0, density)
            grid.addView(span, spanParams)
            grid.addView(cell, cellParams)
            root.addView(grid, frame(8.0, 8.0, px(108.0, density), px(64.0, density), density))
            named["span"] = span
            named["cell"] = cell
        }
        "layered-views" -> {
            val stage = FrameLayout(activity)
            stage.setBackgroundColor(androidColor("#e7e1d6"))
            applyOwnedClip(stage, "visible", "ownership")
            val child = colorBox(activity, "#921c36")
            val childBox = BoxSpec(if (negative) 0.0 else 24.0, if (negative) 0.0 else 16.0, 36.0, 20.0, "#921c36")
            child.addTo(stage, childBox, density)
            stage.addTo(root, BoxSpec(28.0, 18.0, 160.0, 90.0, "#e7e1d6"), density)
            named["parent"] = stage
            named["child"] = child
            meta.put("clipChildren", stage.clipChildren)
        }
        "layout-text" -> {
            val run = text(activity, "Wrap boundary for glyph ink.", 16f)
            run.includeFontPadding = false
            if (android.os.Build.VERSION.SDK_INT >= 28) run.lineHeight = px(24.0, density)
            root.addView(run, frame(8.0, 8.0, px(if (negative) 420.0 else 90.0, density), LinearLayout.LayoutParams.WRAP_CONTENT, density))
            named["run"] = run
        }
        "scale-image" -> {
            val image = ImageView(activity)
            image.setImageBitmap(mark)
            image.scaleType = if (negative) ImageView.ScaleType.FIT_CENTER else ImageView.ScaleType.CENTER_CROP
            image.adjustViewBounds = false
            root.addView(image, frame(8.0, 8.0, px(48.0, density), px(32.0, density), density))
            named["image"] = image
            meta.put("intrinsic", JSONObject().put("width", mark.width).put("height", mark.height))
        }
        "editable-text" -> {
            val field = EditText(activity)
            field.setText(if (negative) "" else "Ada")
            field.setPadding(0, 0, 0, 0)
            field.background = ColorDrawable(AndroidColor.WHITE)
            field.setTextColor(androidColor("#1a1a1a"))
            field.textSize = 16f
            root.addView(field, frame(8.0, 8.0, px(120.0, density), px(28.0, density), density))
            named["field"] = field
            meta.put("text", field.text?.toString() ?: "")
        }
        "button" -> {
            val button = Button(activity)
            button.text = "Save"
            button.isAllCaps = false
            button.isEnabled = negative
            button.background = ColorDrawable(androidColor("#921c36"))
            button.setTextColor(AndroidColor.WHITE)
            button.setPadding(0, 0, 0, 0)
            var fired = false
            button.setOnClickListener { fired = true }
            root.addView(button, frame(8.0, 8.0, px(72.0, density), px(32.0, density), density))
            named["button"] = button
            val bitmap = render(root, px(logicalW.toDouble(), density), px(logicalH.toDouble(), density))
            val clicked = button.performClick()
            meta.put("enabled", button.isEnabled).put("clicked", clicked && fired).put("width", button.width).put("text", button.text.toString())
            named.forEach { (name, view) -> layout.put(name, rectJson(relativeTo(root, view))) }
            return Drawn(bitmap, meta)
        }
        "scroll-container" -> {
            val outer = FrameLayout(activity)
            outer.clipChildren = true
            val scroll = ScrollView(activity)
            val content = LinearLayout(activity)
            content.orientation = LinearLayout.VERTICAL
            val head = colorBox(activity, "#921c36")
            val tail = colorBox(activity, "#16745c")
            content.addView(head, LinearLayout.LayoutParams(px(80.0, density), px(30.0, density)))
            content.addView(tail, LinearLayout.LayoutParams(px(80.0, density), px(60.0, density)))
            scroll.addView(content)
            outer.addView(scroll, frame(8.0, 0.0, px(80.0, density), px(36.0, density), density))
            root.addView(outer, frame(8.0, 8.0, px(70.0, density), px(30.0, density), density))
            val widthPx = px(logicalW.toDouble(), density)
            val heightPx = px(logicalH.toDouble(), density)
            root.measure(View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY))
            root.layout(0, 0, widthPx, heightPx)
            scroll.scrollTo(0, px(if (negative) 0.0 else 24.0, density))
            val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
            Canvas(bitmap).apply { drawColor(AndroidColor.WHITE); root.draw(this) }
            named["outer"] = outer
            named["port"] = scroll
            named.forEach { (name, view) -> layout.put(name, rectJson(relativeTo(root, view))) }
            meta.put("scrollY", scroll.scrollY).put("outerClipChildren", outer.clipChildren)
            return Drawn(bitmap, meta)
        }
        "resolve-attributes" -> {
            val card = View(activity)
            card.background = ColorDrawable(androidColor("#921c36"))
            card.setPadding(px(18.0, density), px(18.0, density), px(18.0, density), px(18.0, density))
            root.addView(card, frame(8.0, 8.0, px(60.0, density), px(44.0, density), density))
            named["card"] = card
            meta.put("orderRepresented", false)
        }
        "resolve-theme" -> {
            val provided = colorBox(activity, "#921c36")
            val sibling = View(activity)
            val typed = TypedValue()
            val resolved = activity.theme.resolveAttribute(android.R.attr.colorBackground, typed, true)
            val color = if (resolved && typed.type in TypedValue.TYPE_FIRST_COLOR_INT..TypedValue.TYPE_LAST_COLOR_INT) typed.data else AndroidColor.BLACK
            sibling.setBackgroundColor(if (negative) androidColor("#921c36") else color)
            root.addView(provided, frame(8.0, 8.0, px(20.0, density), px(16.0, density), density))
            root.addView(sibling, frame(8.0, 28.0, px(20.0, density), px(16.0, density), density))
            named["provided"] = provided
            named["sibling"] = sibling
            meta.put("resolvedTheme", JSONObject().put("resolved", resolved).put("color", color))
        }
        "resolve-dimension" -> {
            val parent = View(activity)
            val child = colorBox(activity, "#921c36")
            val dp = colorBox(activity, "#16745c")
            val parentWidth = px(200.0, density)
            parent.addTo(root, BoxSpec(8.0, 8.0, 200.0, 16.0, "#ffffff"), density)
            val childWidth = if (negative) px(10.0, density) else parentWidth / 2
            val childParams = FrameLayout.LayoutParams(childWidth, px(16.0, density))
            childParams.leftMargin = px(8.0, density)
            childParams.topMargin = px(8.0, density)
            childParams.gravity = Gravity.TOP or Gravity.START
            root.addView(child, childParams)
            dp.addTo(root, BoxSpec(8.0, 32.0, 48.0, 16.0, "#16745c"), density)
            named["parent"] = parent
            named["child"] = child
            named["dp"] = dp
        }
        "order-by-z" -> {
            val group = FrameLayout(activity)
            group.elevation = if (negative) 0f else 8f
            val inner = colorBox(activity, "#16745c")
            inner.elevation = 16f
            val outer = colorBox(activity, "#921c36")
            outer.elevation = if (negative) 2f else 1f
            group.addView(inner, FrameLayout.LayoutParams(px(50.0, density), px(40.0, density)))
            root.addView(group, frame(16.0, 16.0, px(70.0, density), px(60.0, density), density))
            root.addView(outer, frame(44.0, 36.0, px(50.0, density), px(40.0, density), density))
            named["group"] = group
            named["inner"] = inner
            named["outer"] = outer
            meta.put("groupElevation", group.elevation.toDouble()).put("outerElevation", outer.elevation.toDouble())
        }
        else -> return null
    }
    val bitmap = render(root, px(logicalW.toDouble(), density), px(logicalH.toDouble(), density))
    named.forEach { (name, view) -> layout.put(name, rectJson(relativeTo(root, view))) }
    return Drawn(bitmap, meta)
}

private fun colorBox(activity: ComponentActivity, hex: String) = View(activity).apply { setBackgroundColor(androidColor(hex)) }

private fun text(activity: ComponentActivity, value: String, size: Float) = TextView(activity).apply {
    text = value
    setTextColor(androidColor("#1a1a1a"))
    textSize = size
    includeFontPadding = false
    setPadding(0, 0, 0, 0)
}

private fun frame(x: Double, y: Double, width: Int, height: Int, density: Float): FrameLayout.LayoutParams {
    val params = FrameLayout.LayoutParams(width, height)
    params.leftMargin = px(x, density)
    params.topMargin = px(y, density)
    params.gravity = Gravity.TOP or Gravity.START
    return params
}

private fun Round2Test.captureCompose(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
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

private fun Round2Test.drawComposeContent(widthPx: Int, heightPx: Int): Bitmap {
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

private fun placedJson(placed: Map<String, IntArray>): JSONObject {
    val json = JSONObject()
    for ((name, rect) in placed) json.put(name, rectJson(rect))
    return json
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

private fun markBitmap(): Bitmap {
    val bitmap = Bitmap.createBitmap(80, 40, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    val paint = Paint()
    paint.color = AndroidColor.RED
    canvas.drawRect(0f, 0f, 8f, 40f, paint)
    paint.color = AndroidColor.rgb(0, 170, 0)
    canvas.drawRect(30f, 8f, 42f, 20f, paint)
    paint.color = AndroidColor.BLUE
    canvas.drawRect(70f, 0f, 80f, 10f, paint)
    return bitmap
}
