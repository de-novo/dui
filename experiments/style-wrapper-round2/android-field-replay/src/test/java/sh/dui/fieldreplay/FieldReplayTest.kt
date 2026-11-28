package sh.dui.fieldreplay

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.Paint
import android.view.MotionEvent
import android.view.View
import android.view.ViewGroup
import android.view.accessibility.AccessibilityNodeInfo
import androidx.activity.ComponentActivity
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.semantics.SemanticsProperties
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.click
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onNodeWithText
import androidx.compose.ui.test.onRoot
import androidx.compose.ui.test.performTouchInput
import java.io.File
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
class FieldReplayTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun replay() {
        val out = File(System.getProperty("fieldreplay.out") ?: "evidence")
        out.mkdirs()
        val plan = JSONObject(File(System.getProperty("fieldreplay.plan") ?: "evidence/plan.json").readText())
        val report = JSONObject()
        val rowsOut = JSONArray()
        val errors = JSONArray()
        report.put("rows", rowsOut)
        try {
            report.put("oracle", oracle())
            report.put("nativeProbe", nativeProbe(out))
            report.put("classpath", classpath())
            report.put("prior", prior())
            val holder = ReplayHolder()
            val markSpec = plan.getJSONObject("visuals").getJSONObject("scale-image").getJSONObject("mark")
            val mark = markBitmap(markSpec)
            writePng(mark, File(out, "mark.png"))
            holder.mark = mark.asImageBitmap()
            composeRule.setContent { ComposeReference(holder) }
            val rows = plan.getJSONArray("rows")
            val visuals = plan.getJSONObject("visuals")
            val drivePlates = mutableListOf<Plate>()
            val pairPlates = mutableListOf<Plate>()
            for (index in 0 until rows.length()) {
                val row = rows.getJSONObject(index)
                rowsOut.put(measureRow(out, plan, row, visuals, holder, mark, drivePlates, pairPlates, errors))
                println("field-replay ${row.getString("id")} errors=${errors.length()}")
            }
            writePlates(out, "plate-drive", drivePlates)
            writePlates(out, "plate-pair", pairPlates)
            report.put("status", if (errors.length() == 0) "recorded" else "recorded-with-errors")
            report.put("errors", errors)
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("field-replay status=${report.optString("status")} rows=${rowsOut.length()} errors=${errors.length()}")
        }
        if (errors.length() > 0) throw AssertionError(errors.toString(2))
    }
}

private fun classpath() = JSONObject()
    .put("material3TextField", loadable("androidx.compose.material3.TextFieldKt"))
    .put("material3Button", loadable("androidx.compose.material3.ButtonKt"))
    .put("foundationGrid", loadable("androidx.compose.foundation.layout.GridKt"))
    .put("lazyVerticalGrid", loadable("androidx.compose.foundation.lazy.grid.LazyGridDslKt"))
    .put("basicTextFieldOnClasspath", loadable("androidx.compose.foundation.text.BasicTextFieldKt"))
    .put("basicTextFieldUsedAsReference", false)
    .put("lazyVerticalGridUsedAsReference", false)

private fun prior() = JSONObject()
    .put("cause", "Round2Test.renderRow and drawRow take the operation and a negative flag. The report copies plan.fields into consumed, and the drawer never reads them.")
    .put("evidence", "renderRow(holder, mark, id, operation, negative, width, height, blocker) and drawRow(id, operation, negative, logicalW, logicalH, mark). Spacing, axis, span, text, fit, and the other arms are literals inside those functions.")
    .put("impact", "A change to a plan field cannot change those pixels. The negative boolean can, including changes that are not plan fields, such as the text measure width.")
    .put("fixSite", "experiments/style-wrapper-round2/android-field-replay/src/test/java/sh/dui/fieldreplay/Adapter.kt drawView")

private fun FieldReplayTest.measureRow(
    out: File,
    plan: JSONObject,
    row: JSONObject,
    visuals: JSONObject,
    holder: ReplayHolder,
    mark: Bitmap,
    drivePlates: MutableList<Plate>,
    pairPlates: MutableList<Plate>,
    errors: JSONArray,
): JSONObject {
    val id = row.getString("id")
    val sourceOperation = row.getString("sourceOperation")
    val viewOperation = row.getString("viewOperation")
    val visual = visuals.getJSONObject(viewOperation)
    val arms = row.getJSONArray("arms")
    val viewports = plan.getJSONArray("viewports")
    val viewportNotes = JSONArray()
    var usedView: List<String> = emptyList()
    var usedCompose: List<String> = emptyList()
    for (viewportIndex in 0 until viewports.length()) {
        val viewport = viewports.getJSONObject(viewportIndex)
        val width = viewport.getInt("width")
        val height = viewport.getInt("height")
        val armNotes = JSONArray()
        val viewShots = linkedMapOf<String, Bitmap>()
        val composeShots = linkedMapOf<String, Bitmap>()
        var viewRepeat = Diff()
        var composeRepeat = Diff()
        var composeHeld: String? = null
        for (armIndex in 0 until arms.length()) {
            val arm = arms.getJSONObject(armIndex)
            val name = arm.getString("name")
            val fields = arm.getJSONObject("plan").getJSONObject("fields")
            try {
                holder.placed.clear()
                holder.clicks = 0
                holder.operation = sourceOperation
                holder.fieldsJson = fields.toString()
                holder.visualsJson = visual.toString()
                holder.logicalW = width
                holder.logicalH = height
                holder.tick += 1
                composeRule.waitForIdle()
                val (composeA, kind) = capture(width, height)
                holder.tick += 1
                composeRule.waitForIdle()
                val (composeB, _) = capture(width, height)
                composeHeld = holder.hold
                usedCompose = holder.composeUsed
                writePng(composeA, File(out, "compose-$id-$name-$width-a.png"))
                writePng(composeB, File(out, "compose-$id-$name-$width-b.png"))
                val drawnA = drawView(composeRule.activity, viewOperation, PlanFields(fields), visual, mark, width, height)
                val drawnB = drawView(composeRule.activity, viewOperation, PlanFields(fields), visual, mark, width, height)
                usedView = drawnA.used
                writePng(drawnA.bitmap, File(out, "view-$id-$name-$width-a.png"))
                writePng(drawnB.bitmap, File(out, "view-$id-$name-$width-b.png"))
                viewShots[name] = drawnA.bitmap
                composeShots[name] = composeA
                if (name == "authored") {
                    viewRepeat = compare(drawnA.bitmap, drawnB.bitmap)
                    composeRepeat = compare(composeA, composeB)
                }
                val interaction = if (viewOperation == "button") interactions(holder, fields.getString("label"), drawnA) else JSONObject.NULL
                if (interaction is JSONObject) {
                    val enabled = fields.getBoolean("enabled")
                    if (interaction.getInt("touchFired") != if (enabled) 1 else 0) {
                        errors.put("$id $name@$width touch fired ${interaction.getInt("touchFired")} while enabled=$enabled")
                    }
                    if (interaction.getInt("accessibilityFired") != if (enabled) 1 else 0) {
                        errors.put("$id $name@$width accessibility action fired ${interaction.getInt("accessibilityFired")} while enabled=$enabled")
                    }
                    if (interaction.getBoolean("widgetEnabled") != enabled) {
                        errors.put("$id $name@$width widget enabled ${interaction.getBoolean("widgetEnabled")} while enabled=$enabled")
                    }
                    val composeTouch = interaction.getJSONObject("compose")
                    if (composeTouch.has("fired") && composeTouch.getInt("fired") != if (enabled) 1 else 0) {
                        errors.put("$id $name@$width compose touch fired ${composeTouch.getInt("fired")} while enabled=$enabled")
                    }
                    if (composeTouch.has("semanticsDisabled") && composeTouch.getBoolean("semanticsDisabled") == enabled) {
                        errors.put("$id $name@$width compose semantics disabled=${composeTouch.getBoolean("semanticsDisabled")} while enabled=$enabled")
                    }
                }
                val checks = checks(viewOperation, fields, visual, holder.placed, drawnA, composeA, drawnA.bitmap)
                val against = if (composeHeld == null) compare(composeA, drawnA.bitmap) else null
                armNotes.put(
                    JSONObject()
                        .put("name", name)
                        .put("unseen", arm.getBoolean("unseen"))
                        .put("fields", fields)
                        .put("composeKind", kind)
                        .put("composeHold", composeHeld ?: JSONObject.NULL)
                        .put("nonblank", JSONObject().put("compose", nonblank(composeA)).put("view", nonblank(drawnA.bitmap)))
                        .put("viewRepeat", if (name == "authored") diffJson(viewRepeat) else JSONObject.NULL)
                        .put("composeRepeat", if (name == "authored") diffJson(composeRepeat) else JSONObject.NULL)
                        .put("viewAgainstCompose", if (against == null) JSONObject.NULL else diffJson(against))
                        .put("withinComposeRepeat", if (against == null) JSONObject.NULL else withinRepeat(against, composeRepeat))
                        .put("view", drawnA.meta)
                        .put("composePlaced", placedJson(holder.placed))
                        .put("interaction", interaction)
                        .put("checks", checks),
                )
                if (name == "authored" && composeA != null) {
                    pairPlates.add(
                        Plate(
                            "$id-$width",
                            width,
                            listOf(
                                "compose" to composeA,
                                "view" to drawnA.bitmap,
                                "delta" to if (against == null) drawnA.bitmap else deltaBitmap(composeA, drawnA.bitmap, 220, 130),
                            ),
                        ),
                    )
                }
            } catch (thrown: Throwable) {
                errors.put("$id $name $width: ${thrown.javaClass.simpleName}: ${thrown.message}")
                armNotes.put(JSONObject().put("name", name).put("error", thrown.stackTraceToString()))
            }
        }
        val authored = viewShots["authored"]
        val twin = viewShots["twin"]
        val unseen = viewShots["unseen"]
        val viewDrives = if (authored != null && twin != null && unseen != null) {
            JSONObject()
                .put("twin", diffJson(compare(authored, twin)))
                .put("unseen", diffJson(compare(authored, unseen)))
                .put("unseenMoves", compare(authored, unseen).over20 > viewRepeat.over20)
                .put("twinMoves", compare(authored, twin).over20 > viewRepeat.over20)
        } else {
            JSONObject.NULL
        }
        val composeDrives = if (composeHeld == null && composeShots.size == 3) {
            val a = composeShots.getValue("authored")
            JSONObject()
                .put("twin", diffJson(compare(a, composeShots.getValue("twin"))))
                .put("unseen", diffJson(compare(a, composeShots.getValue("unseen"))))
                .put("twinMoves", compare(a, composeShots.getValue("twin")).over20 > composeRepeat.over20)
                .put("unseenMoves", compare(a, composeShots.getValue("unseen")).over20 > composeRepeat.over20)
        } else {
            JSONObject.NULL
        }
        if (authored != null && twin != null && unseen != null) {
            drivePlates.add(Plate("$id-$width", width, listOf("authored" to authored, "twin" to twin, "unseen" to unseen)))
        }
        val unseenMoves = viewDrives is JSONObject && viewDrives.optBoolean("unseenMoves")
        val viewOrderUnsupported = viewOperation == "resolve-attributes"
        if (!unseenMoves && !viewOrderUnsupported) errors.put("$id@$width view unseen arm did not move pixels past the view repeat")
        if (composeHeld == null && composeDrives is JSONObject && !composeDrives.optBoolean("unseenMoves")) {
            errors.put("$id@$width compose unseen arm did not move pixels past the compose repeat")
        }
        if (viewOrderUnsupported && viewDrives is JSONObject && composeDrives is JSONObject) {
            if (viewDrives.optBoolean("twinMoves")) errors.put("$id@$width view declaration order changed pixels")
            if (!composeDrives.optBoolean("twinMoves")) errors.put("$id@$width compose declaration order did not change pixels")
        }
        viewportNotes.put(
            JSONObject()
                .put("width", width)
                .put("height", height)
                .put("composeHold", composeHeld ?: JSONObject.NULL)
                .put("arms", armNotes)
                .put("viewDrives", viewDrives)
                .put("composeDrives", composeDrives),
        )
    }
    val fieldKeys = arms.getJSONObject(0).getJSONObject("plan").getJSONObject("fields").keys().asSequence().toSet()
    val unread = fieldKeys.filter { it !in usedView }
    if (unread.isNotEmpty()) errors.put("$id view adapter did not read ${unread.joinToString(",")}")
    val entry = JSONObject()
        .put("id", id)
        .put("varied", row.getString("varied"))
        .put("assertion", row.getString("assertion"))
        .put("source", JSONObject().put("platform", "compose").put("operation", sourceOperation))
        .put("fact", id)
        .put("viewOperation", viewOperation)
        .put("twinField", row.getString("twinField"))
        .put("unseenField", row.getString("unseenField"))
        .put("usedByView", JSONArray(usedView))
        .put("usedByCompose", JSONArray(usedCompose))
        .put("unreadByView", JSONArray(unread))
        .put("viewports", viewportNotes)
    entry.put("trace", trace(entry))
    entry.put("finding", finding(entry))
    return entry
}

private fun trace(entry: JSONObject) = JSONObject()
    .put("source", "compose/${entry.getJSONObject("source").getString("operation")}")
    .put("fact", entry.getString("fact"))
    .put("usedField", entry.getString("varied"))
    .put("viewOperation", entry.getString("viewOperation"))
    .put("twinField", entry.getString("twinField"))
    .put("unseenField", entry.getString("unseenField"))

private fun finding(entry: JSONObject): JSONObject {
    val id = entry.getString("id")
    val viewports = entry.getJSONArray("viewports")
    val first = viewports.optJSONObject(0) ?: JSONObject()
    val drives = first.opt("viewDrives")
    val hold = first.opt("composeHold")
    val base = when (id) {
        "layout.grid" -> JSONObject()
            .put("cause", "The compose source operation is Grid. foundation-layout in BOM 2024.10.01 has no non-lazy Grid.")
            .put("impact", "There is no paired compose reference. View GridLayout still consumes tracks, items, and spans.")
            .put("fixSite", "ComposeReplay.kt Grid branch. LazyVerticalGrid is not substituted.")
        "control.edit" -> JSONObject()
            .put("cause", "The source operation is TextField, which is material3.TextField. The view lowering is EditText. Decoration, padding, and the hint are different widgets.")
            .put("impact", "Value still has to move both bitmaps. Pixel equality is not a candidate.")
            .put("fixSite", "ComposeReplay.kt Edit. BasicTextField is not the reference.")
        "control.action" -> JSONObject()
            .put("cause", "View.performClick runs the listener when the button is disabled. The enabled field is tested with a window touch and the accessibility click action.")
            .put("impact", "A disabled control can look like it fired if the probe calls performClick.")
            .put("fixSite", "FieldReplayTest.kt interactions. performClick is recorded as a diagnostic and is not the oracle.")
        "style.winner" -> JSONObject()
            .put("cause", "Compose modifier order paints background and padding differently. View.setBackground and setPadding do not.")
            .put("impact", "Swapping declaration order moves compose pixels and leaves the view bitmap unchanged. Removing the background declaration moves both toolkits, because that is a different paint rather than an order change.")
            .put("fixSite", "Adapter.kt resolve-attributes. toolkitOrder is unsupported. The view order pair is not a candidate.")
        "style.default" -> JSONObject()
            .put("cause", "CompositionLocal default and android.R.attr.colorBackground are different values.")
            .put("impact", "Policy can move each toolkit's own pixels while the two toolkits still disagree.")
            .put("fixSite", "ComposeReplay.kt ThemeInk and Adapter.kt resolve-theme. Neither side is recolored to match the other.")
        "flow.inline" -> JSONObject()
            .put("cause", "Compose inline content and a View ReplacementSpan do not share placeholder metrics.")
            .put("impact", "Run contents can change both bitmaps without the bitmaps matching.")
            .put("fixSite", "Adapter.kt spannableRuns. A sibling box is not used in place of the span.")
        "paint.order" -> JSONObject()
            .put("cause", "Compose zIndex reorders drawing. View elevation can reorder and can also paint a shadow.")
            .put("impact", "Overlap color can follow depth while the full bitmap still differs by the shadow.")
            .put("fixSite", "Adapter.kt order-by-z. Depth numbers are the elevation values.")
        else -> JSONObject()
            .put("cause", "The lowered plan field is applied on both toolkits. Fixed geometry and color come from the visual document.")
            .put("impact", "The unseen value has to move pixels, or the field is not driving the replay.")
            .put("fixSite", "Adapter.kt $id")
    }
    return base
        .put("evidence", JSONObject().put("composeHold", hold ?: JSONObject.NULL).put("viewDrives", drives ?: JSONObject.NULL).put("usedByView", entry.getJSONArray("usedByView")))
}

private fun FieldReplayTest.interactions(holder: ReplayHolder, label: String, drawn: Drawn): JSONObject {
    val compose = JSONObject()
    val before = holder.clicks
    try {
        val node = composeRule.onNodeWithText(label)
        val disabled = node.fetchSemanticsNode().config.contains(SemanticsProperties.Disabled)
        node.performTouchInput { click() }
        compose.put("semanticsDisabled", disabled).put("fired", holder.clicks - before)
    } catch (thrown: Throwable) {
        compose.put("fired", holder.clicks - before).put("error", "${thrown.javaClass.simpleName}: ${thrown.message}")
    }
    val button = drawn.named.getValue("button")
    val touchFired = probe(drawn) { touchThroughWindow(drawn) }
    val info = button.createAccessibilityNodeInfo()
    val accessibilityEnabled = info.isEnabled
    val accessibilityFired = probe(drawn) { button.performAccessibilityAction(AccessibilityNodeInfo.ACTION_CLICK, null) }
    val beforePerform = drawn.meta.getJSONObject("clicks").getInt("fired")
    val performReturned = button.performClick()
    val performFired = drawn.meta.getJSONObject("clicks").getInt("fired") - beforePerform
    return JSONObject()
        .put("compose", compose)
        .put("touchFired", touchFired)
        .put("widgetEnabled", button.isEnabled)
        .put("accessibilityEnabled", accessibilityEnabled)
        .put("accessibilityFired", accessibilityFired)
        .put("performClickReturned", performReturned)
        .put("performClickDiagnosticFired", performFired > 0)
        .put("oracle", "window touch and accessibility action; performClick is not the oracle")
}

private fun probe(drawn: Drawn, body: () -> Unit): Int {
    val clicks = drawn.meta.getJSONObject("clicks")
    val start = clicks.getInt("fired")
    body()
    return clicks.getInt("fired") - start
}

private fun FieldReplayTest.touchThroughWindow(drawn: Drawn) {
    val button = drawn.named.getValue("button")
    val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
    val width = drawn.bitmap.width
    val height = drawn.bitmap.height
    content.addView(drawn.root, android.widget.FrameLayout.LayoutParams(width, height))
    try {
        drawn.root.measure(
            View.MeasureSpec.makeMeasureSpec(width, View.MeasureSpec.EXACTLY),
            View.MeasureSpec.makeMeasureSpec(height, View.MeasureSpec.EXACTLY),
        )
        drawn.root.layout(0, 0, width, height)
        val rect = relativeTo(drawn.root, button)
        val x = rect[0] + rect[2] / 2f
        val y = rect[1] + rect[3] / 2f
        val down = MotionEvent.obtain(0L, 16L, MotionEvent.ACTION_DOWN, x, y, 0)
        val up = MotionEvent.obtain(0L, 48L, MotionEvent.ACTION_UP, x, y, 0)
        drawn.root.dispatchTouchEvent(down)
        drawn.root.dispatchTouchEvent(up)
        down.recycle()
        up.recycle()
        // View.onTouchEvent posts the click. The compose rule owns the paused main looper.
        composeRule.waitForIdle()
    } finally {
        content.removeView(drawn.root)
    }
}

private fun checks(
    operation: String,
    fields: JSONObject,
    visuals: JSONObject,
    placed: Map<String, IntArray>,
    drawn: Drawn,
    compose: Bitmap,
    view: Bitmap,
): JSONObject {
    val result = JSONObject()
    val layout = drawn.meta.getJSONObject("layout")
    when (operation) {
        "vertical-layout" -> {
            result.put("spacing", fields.getInt("spacing"))
            result.put("composeGap", gap(placed["a"], placed["b"]))
            result.put("viewGap", gap(jsonRect(layout, "a"), jsonRect(layout, "b")))
        }
        "linear-layout" -> {
            result.put("axis", fields.getString("axis")).put("spacing", fields.getInt("spacing"))
            result.put("composeIconRight", rightOf(placed["label"], placed["icon"]))
            result.put("composeIconBelow", below(placed["label"], placed["icon"]))
            result.put("viewIconRight", rightOf(jsonRect(layout, "label"), jsonRect(layout, "icon")))
            result.put("viewIconBelow", below(jsonRect(layout, "label"), jsonRect(layout, "icon")))
        }
        "grid-layout" -> {
            result.put("viewSpan", rectJsonOrNull(layout, "span")).put("viewB", rectJsonOrNull(layout, "b")).put("viewC", rectJsonOrNull(layout, "c"))
        }
        "layout-text" -> result.put("compose", rectJsonOrNull(placed["run"])).put("view", rectJsonOrNull(layout, "run")).put("text", fields.getString("text"))
        "scale-image" -> {
            val image = jsonRect(layout, "image")
            val composeImage = placed["image"]
            if (image != null) {
                result.put("viewCenterLeft", sample(view, image[0] + 1, image[1] + image[3] / 2))
                result.put("viewTopLeft", sample(view, image[0] + 1, image[1] + 1))
            }
            if (composeImage != null) {
                result.put("composeCenterLeft", sample(compose, composeImage[0] + 1, composeImage[1] + composeImage[3] / 2))
                result.put("composeTopLeft", sample(compose, composeImage[0] + 1, composeImage[1] + 1))
            }
            result.put("fit", fields.getString("fit"))
        }
        "editable-text" -> result.put("value", fields.getString("value")).put("viewText", drawn.meta.optString("text"))
        "button" -> result.put("enabled", fields.getBoolean("enabled")).put("label", fields.getString("label"))
            .put("measured", JSONObject().put("width", drawn.meta.optInt("measuredWidth")).put("height", drawn.meta.optInt("measuredHeight")))
        "scroll-container" -> {
            val port = jsonRect(layout, "port")
            val composePort = placed["port"]
            if (port != null) result.put("viewPort", sample(view, port[0] + 4, port[1] + 8))
            if (composePort != null) result.put("composePort", sample(compose, composePort[0] + 4, composePort[1] + 8))
            result.put("offset", fields.getInt("offset")).put("scrollY", drawn.meta.optInt("scrollY"))
        }
        "resolve-attributes" -> {
            val card = jsonRect(layout, "card")
            val composeCard = placed["card"]
            if (card != null) {
                result.put("viewEdge", sample(view, card[0] + 2, card[1] + 2))
                result.put("viewCenter", sample(view, card[0] + card[2] / 2, card[1] + card[3] / 2))
            }
            if (composeCard != null) {
                result.put("composeEdge", sample(compose, composeCard[0] + 2, composeCard[1] + 2))
                result.put("composeCenter", sample(compose, composeCard[0] + composeCard[2] / 2, composeCard[1] + composeCard[3] / 2))
            }
        }
        "resolve-theme" -> {
            result.put("policy", fields.getString("policy"))
            result.put("viewProvided", sampleNamed(view, layout, "provided"))
            result.put("viewSibling", sampleNamed(view, layout, "sibling"))
            result.put("composeProvided", sampleNamed(compose, placed, "provided"))
            result.put("composeSibling", sampleNamed(compose, placed, "sibling"))
        }
        "resolve-dimension" -> {
            result.put("value", fields.getInt("value")).put("unit", fields.getString("unit"))
            result.put("viewChild", rectJsonOrNull(layout, "child")).put("viewWitness", rectJsonOrNull(layout, "witness"))
            result.put("composeChild", rectJsonOrNull(placed["child"])).put("composeWitness", rectJsonOrNull(placed["witness"]))
        }
        "order-by-z" -> {
            val overlap = overlapOf(jsonRect(layout, "inner"), jsonRect(layout, "outer"))
            val composeOverlap = overlapOf(placed["inner"], placed["outer"])
            if (overlap != null) result.put("viewOverlap", sample(view, overlap[0], overlap[1]))
            if (composeOverlap != null) result.put("composeOverlap", sample(compose, composeOverlap[0], composeOverlap[1]))
            result.put("depth", fields.getJSONObject("depth"))
        }
        "styled-text" -> result.put("runs", fields.getJSONArray("runs")).put("view", rectJsonOrNull(layout, "runs")).put("compose", rectJsonOrNull(placed["runs"]))
    }
    if (visuals.length() == 0) result.put("visuals", "empty")
    return result
}

private fun gap(first: IntArray?, second: IntArray?): Any {
    if (first == null || second == null) return JSONObject.NULL
    return if (second[1] >= first[1]) second[1] - (first[1] + first[3]) else second[0] - (first[0] + first[2])
}

private fun rightOf(label: IntArray?, icon: IntArray?) = label != null && icon != null && icon[0] + 1 >= label[0] + label[2] && icon[1] < label[1] + label[3]
private fun below(label: IntArray?, icon: IntArray?) = label != null && icon != null && icon[1] + 1 >= label[1] + label[3]

private fun overlapOf(first: IntArray?, second: IntArray?): IntArray? {
    if (first == null || second == null) return null
    val left = maxOf(first[0], second[0])
    val top = maxOf(first[1], second[1])
    val right = minOf(first[0] + first[2], second[0] + second[2])
    val bottom = minOf(first[1] + first[3], second[1] + second[3])
    if (right - left < 2 || bottom - top < 2) return null
    return intArrayOf((left + right) / 2, (top + bottom) / 2)
}

private fun jsonRect(layout: JSONObject, name: String): IntArray? {
    if (!layout.has(name) || layout.isNull(name)) return null
    val rect = layout.getJSONObject(name)
    return intArrayOf(rect.getInt("x"), rect.getInt("y"), rect.getInt("width"), rect.getInt("height"))
}

private fun rectJsonOrNull(rect: IntArray?) = rect?.let { rectJson(it) } ?: JSONObject.NULL

private fun rectJsonOrNull(layout: JSONObject, name: String): Any {
    val rect = jsonRect(layout, name) ?: return JSONObject.NULL
    return rectJson(rect)
}

private fun sampleNamed(bitmap: Bitmap, layout: JSONObject, name: String): Any {
    val rect = jsonRect(layout, name) ?: return JSONObject.NULL
    return sample(bitmap, rect[0] + rect[2] / 2, rect[1] + rect[3] / 2)
}

private fun sampleNamed(bitmap: Bitmap, placed: Map<String, IntArray>, name: String): Any {
    val rect = placed[name] ?: return JSONObject.NULL
    return sample(bitmap, rect[0] + rect[2] / 2, rect[1] + rect[3] / 2)
}

private fun placedJson(placed: Map<String, IntArray>): JSONObject {
    val json = JSONObject()
    for ((name, rect) in placed) json.put(name, rectJson(rect))
    return json
}

private fun markBitmap(spec: JSONObject): Bitmap {
    val bitmap = Bitmap.createBitmap(spec.getInt("width"), spec.getInt("height"), Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    val paint = Paint()
    val bars = spec.getJSONArray("bars")
    for (index in 0 until bars.length()) {
        val bar = bars.getJSONObject(index)
        paint.color = androidColor(bar.getString("color"))
        canvas.drawRect(bar.getInt("x").toFloat(), bar.getInt("y").toFloat(), (bar.getInt("x") + bar.getInt("width")).toFloat(), (bar.getInt("y") + bar.getInt("height")).toFloat(), paint)
    }
    return bitmap
}

private fun FieldReplayTest.capture(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
    val density = composeRule.density.density
    val widthPx = px(expectedW.toDouble(), density)
    val heightPx = px(expectedH.toDouble(), density)
    return try {
        val image = composeRule.onRoot().captureToImage().asAndroidBitmap().copy(Bitmap.Config.ARGB_8888, false)
        if (image.width == widthPx && image.height == heightPx) image to "compose-captureToImage"
        else drawCompose(widthPx, heightPx) to "compose-view-draw-after-capture-${image.width}x${image.height}"
    } catch (thrown: Throwable) {
        drawCompose(widthPx, heightPx) to "compose-view-draw-after-${thrown.javaClass.simpleName}"
    }
}

private fun FieldReplayTest.drawCompose(widthPx: Int, heightPx: Int): Bitmap {
    val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
    val composeView = content.getChildAt(0)
    composeView.measure(View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY))
    composeView.layout(0, 0, widthPx, heightPx)
    composeRule.waitForIdle()
    val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    composeView.draw(canvas)
    return bitmap
}
