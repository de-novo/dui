package sh.dui.gridsource

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.view.View
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33], qualifiers = "mdpi")
class GridSourceTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun wholeFrameComparisonRequiresTheSameShape() {
        val source = Bitmap.createBitmap(2, 3, Bitmap.Config.ARGB_8888)
        source.eraseColor(AndroidColor.BLACK)
        val transposed = Bitmap.createBitmap(3, 2, Bitmap.Config.ARGB_8888)
        transposed.eraseColor(AndroidColor.BLACK)
        assertThrows(IllegalArgumentException::class.java) { compare(source, transposed) }

        val candidate = checkNotNull(source.copy(Bitmap.Config.ARGB_8888, true))
        candidate.setPixel(0, 0, AndroidColor.rgb(20, 0, 0))
        candidate.setPixel(1, 2, AndroidColor.rgb(21, 0, 0))
        assertEquals(Diff(area = 6, any = 2, over20 = 1, maxDelta = 21), compare(source, candidate))
    }

    @Test fun grid() {
        val out = File(checkNotNull(System.getProperty("gridsource.out")))
        out.mkdirs()
        val plan = JSONObject(File(checkNotNull(System.getProperty("gridsource.plan"))).readText())
        val report = JSONObject()
        val errors = JSONArray()
        report.put("arms", JSONArray())
        try {
            report.put("oracle", oracle())
            val probe = nativeProbe(out)
            report.put("nativeProbe", probe)
            check(probe.getBoolean("matchesDrawnColor")) { "Native Canvas probe failed its color readback" }
            report.put("classpath", classpath())
            report.put("pins", plan.getJSONObject("pins"))
            val holder = GridHolder()
            composeRule.setContent { androidx.compose.runtime.key(holder.tick) { ComposeGrid(holder) } }
            val visuals = plan.getJSONObject("visuals")
            val arms = plan.getJSONArray("arms")
            val viewports = plan.getJSONArray("viewports")
            val plates = mutableListOf<Plate>()
            val viewportNotes = JSONArray()
            for (viewportIndex in 0 until viewports.length()) {
                val viewport = viewports.getJSONObject(viewportIndex)
                viewportNotes.put(measureViewport(out, viewport, arms, visuals, holder, plates, errors))
            }
            writePlates(out, plates)
            report.put("viewports", viewportNotes)
            report.put("errors", errors)
            report.put("status", if (errors.length() == 0) "recorded" else "recorded-with-errors")
            report.put("grade", grade(viewportNotes))
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("grid-source status=${report.optString("status")} errors=${errors.length()}")
        }
    }
}

private fun classpath() = JSONObject()
    .put("foundationGrid", loadable("androidx.compose.foundation.layout.GridKt"))
    .put("lazyVerticalGrid", loadable("androidx.compose.foundation.lazy.grid.LazyGridDslKt"))
    .put("lazyVerticalGridUsedAsReference", false)

private fun GridSourceTest.measureViewport(
    out: File,
    viewport: JSONObject,
    arms: JSONArray,
    visuals: JSONObject,
    holder: GridHolder,
    plates: MutableList<Plate>,
    errors: JSONArray,
): JSONObject {
    val width = viewport.getInt("width")
    val height = viewport.getInt("height")
    val density = composeRule.density.density
    val widthPx = px(width.toDouble(), density)
    val heightPx = px(height.toDouble(), density)
    val note = JSONObject().put("width", width).put("height", height).put("density", density.toDouble()).put("widthPx", widthPx).put("heightPx", heightPx)
    if (density != 1f) errors.put("density@$width was $density")
    val armNotes = JSONArray()
    val composeShots = linkedMapOf<String, Bitmap>()
    val viewShots = linkedMapOf<String, Bitmap>()
    val composeRects = linkedMapOf<String, JSONObject>()
    val viewRects = linkedMapOf<String, JSONObject>()
    var composeRepeat = Diff()
    var viewRepeat = Diff()
    for (index in 0 until arms.length()) {
        val arm = arms.getJSONObject(index)
        val name = arm.getString("name")
        val armVisuals = JSONObject(visuals.toString())
            .put("itemWidthCells", arm.getJSONObject("itemWidthCells"))
            .put("itemHeightCells", arm.getJSONObject("itemHeightCells"))
        composeRule.runOnIdle {
            holder.placed.clear()
            holder.fieldsJson = arm.getJSONObject("composeFields").toString()
            holder.rowSpanJson = arm.getJSONObject("composeFields").optJSONObject("rowSpan")?.toString() ?: "{}"
            holder.visualsJson = armVisuals.toString()
            holder.logicalW = width
            holder.logicalH = height
            holder.tick += 1
        }
        composeRule.waitForIdle()
        val composeA = drawCompose(widthPx, heightPx)
        composeRects[name] = placedJson(holder.placed)
        composeRule.runOnIdle { holder.tick += 1 }
        composeRule.waitForIdle()
        val composeB = drawCompose(widthPx, heightPx)
        val viewA = drawGrid(composeRule.activity, PlanFields(arm.getJSONObject("viewFields")), armVisuals, widthPx, heightPx, density)
        val viewB = drawGrid(composeRule.activity, PlanFields(arm.getJSONObject("viewFields")), armVisuals, widthPx, heightPx, density)
        for (frame in listOf(composeA, composeB, viewA.bitmap, viewB.bitmap)) {
            require(frame.width == widthPx && frame.height == heightPx) {
                "$name expected ${widthPx}x${heightPx} but captured ${frame.width}x${frame.height}"
            }
        }
        writePng(composeA, File(out, "compose-$name-$width-a.png"))
        writePng(composeB, File(out, "compose-$name-$width-b.png"))
        writePng(viewA.bitmap, File(out, "view-$name-$width-a.png"))
        writePng(viewB.bitmap, File(out, "view-$name-$width-b.png"))
        val composePair = compare(composeA, composeB)
        val viewPair = compare(viewA.bitmap, viewB.bitmap)
        if (name == "authored") {
            composeRepeat = composePair
            viewRepeat = viewPair
        }
        val paired = compare(composeA, viewA.bitmap)
        val composeInk = nonblank(composeA)
        val viewInk = nonblank(viewA.bitmap)
        composeShots[name] = composeA
        viewShots[name] = viewA.bitmap
        viewRects[name] = viewA.meta.getJSONObject("rects")
        val colors = visuals.getJSONObject("colors")
        val inkAtCenters = JSONObject()
        for ((toolkit, frame, rects) in listOf(
            Triple("compose", composeA, composeRects.getValue(name)),
            Triple("view", viewA.bitmap, viewRects.getValue(name)),
        )) {
            inkAtCenters.put(toolkit, colors.keys().asSequence().all { item ->
                centerHasColor(frame, rects.getJSONObject(item), androidColor(colors.getString(item)))
            })
        }
        armNotes.put(
            JSONObject()
                .put("name", name)
                .put("composeKind", "compose-view-draw")
                .put("itemCentersPainted", inkAtCenters)
                .put("composeUsed", JSONArray(holder.used))
                .put("viewUsed", JSONArray(viewA.used))
                .put("nonblank", JSONObject().put("compose", composeInk).put("view", viewInk))
                .put("composeRepeat", diffJson(composePair))
                .put("viewRepeat", diffJson(viewPair))
                .put("viewAgainstCompose", diffJson(paired))
                .put("withinComposeRepeat", withinRepeat(paired, composePair))
                .put("composeRects", composeRects[name])
                .put("viewRects", viewRects[name])
                .put("viewRowSpecs", viewA.meta.getJSONObject("rowSpecs"))
                .put("changedFields", arm.getJSONArray("changed")),
        )
        if (composeInk == 0 || viewInk == 0) errors.put("$name@$width blank compose=$composeInk view=$viewInk")
        plates.add(
            Plate(
                width,
                listOf(
                    "compose-$name" to composeA,
                    "view-$name" to viewA.bitmap,
                    "delta-$name" to deltaBitmap(composeA, viewA.bitmap, 220, 130),
                ),
            ),
        )
    }
    val fixedColumns = JSONObject()
    for ((toolkit, shots) in mapOf("compose" to composeShots, "view" to viewShots)) {
        val one = shots.getValue("column1-fixed")
        val two = shots.getValue("column2-fixed")
        fixedColumns.put(toolkit, diffJson(compare(one, two)))
    }
    note.put("fixedColumnChange", fixedColumns)
    val authoredCompose = composeShots["authored"]
    val authoredView = viewShots["authored"]
    val negativeCompose = composeShots["negative"]
    val negativeView = viewShots["negative"]
    val candidateView = viewShots["candidate"]
    val rowCompose = composeShots["rowSpan"]
    val rowView = viewShots["rowSpan"]
    if (authoredCompose != null && negativeCompose != null && authoredView != null && negativeView != null && candidateView != null && rowCompose != null && rowView != null) {
        note.put(
            "negative",
            JSONObject()
                .put("compose", diffJson(compare(authoredCompose, negativeCompose)))
                .put("view", diffJson(compare(authoredView, negativeView))),
        )
        note.put(
            "candidateSpan",
            JSONObject()
                .put("composeAgainstAuthored", diffJson(compare(authoredCompose, composeShots.getValue("candidate"))))
                .put("viewAgainstAuthored", diffJson(compare(authoredView, candidateView)))
                .put("viewAgainstNegative", diffJson(compare(negativeView, candidateView)))
                .put("pair", diffJson(compare(composeShots.getValue("candidate"), candidateView))),
        )
        note.put(
            "rowSpan",
            JSONObject()
                .put("composeAgainstAuthored", diffJson(compare(authoredCompose, rowCompose)))
                .put("viewAgainstAuthored", diffJson(compare(authoredView, rowView))),
        )
        note.put("authoredComposeRepeat", diffJson(composeRepeat))
        note.put("authoredViewRepeat", diffJson(viewRepeat))
    }
    val placement = JSONArray()
    for (heightCells in 1..2) {
        val before = "row1-height$heightCells"
        val after = "row2-height$heightCells"
        val expectedHeight = px(visuals.getJSONObject("cell").getDouble("height") * heightCells, density)
        val observation = JSONObject().put("heightCells", heightCells).put("expectedChildHeightPx", expectedHeight)
        for ((toolkit, rects) in mapOf("compose" to composeRects, "view" to viewRects)) {
            val first = rects.getValue(before)
            val second = rects.getValue(after)
            val sibling1 = first.getJSONObject("c")
            val sibling2 = second.getJSONObject("c")
            val height1 = first.getJSONObject("span").getInt("height")
            val height2 = second.getJSONObject("span").getInt("height")
            val dx = sibling2.getInt("x") - sibling1.getInt("x")
            val dy = sibling2.getInt("y") - sibling1.getInt("y")
            val held = height1 == expectedHeight && height2 == expectedHeight
            observation.put(toolkit, JSONObject()
                .put("childHeightBefore", height1).put("childHeightAfter", height2)
                .put("siblingDx", dx).put("siblingDy", dy)
                .put("heldHeight", held).put("distinguishesPlacement", held && (dx != 0 || dy != 0)))
        }
        val source = observation.getJSONObject("compose")
        val target = observation.getJSONObject("view")
        val pixels = compare(composeShots.getValue(before), composeShots.getValue(after))
        val targetPixels = compare(viewShots.getValue(before), viewShots.getValue(after))
        val samples = (0 until armNotes.length()).map { armNotes.getJSONObject(it) }
            .filter { it.getString("name") == before || it.getString("name") == after }
        val stable = samples.all { arm ->
            listOf("compose", "view").all { toolkit ->
                arm.getJSONObject("nonblank").getInt(toolkit) > 20 &&
                    arm.getJSONObject(toolkit + "Repeat").getInt("deltaOver20") == 0
            }
        }
        observation.put("sourceChange", diffJson(pixels)).put("viewChange", diffJson(targetPixels))
        val isolated = stable && source.getBoolean("distinguishesPlacement") &&
            target.getBoolean("heldHeight") && !target.getBoolean("distinguishesPlacement") &&
            pixels.over20 > 0 && targetPixels.over20 == 0
        observation.put("placementLossIsolated", isolated)
        val repair = "$after-repair"
        val repaired = viewShots.getValue(repair)
        val reference = composeShots.getValue(after)
        val repairedRepeat = (0 until armNotes.length()).map { armNotes.getJSONObject(it) }
            .first { it.getString("name") == repair }
        val repairError = compare(reference, repaired)
        val baselineError = compare(reference, viewShots.getValue(after))
        val sourceHeld = compare(reference, composeShots.getValue(repair))
        val siblingMatches = sameBounds(composeRects.getValue(after), viewRects.getValue(repair), "c")
        val colors = visuals.getJSONObject("colors")
        val contentPresent = colors.keys().asSequence().all { item ->
            val sourceBounds = composeRects.getValue(after).getJSONObject(item)
            val targetBounds = viewRects.getValue(repair).getJSONObject(item)
            val color = androidColor(colors.getString(item))
            centerHasColor(reference, sourceBounds, color) && centerHasColor(repaired, targetBounds, color)
        }
        val repairStable = listOf("compose", "view").all { toolkit ->
            repairedRepeat.getJSONObject("nonblank").getInt(toolkit) > 20 &&
                repairedRepeat.getJSONObject(toolkit + "Repeat").getInt("deltaOver20") == 0
        }
        observation.put("rowSpanRepair", JSONObject()
            .put("sourceChange", diffJson(sourceHeld))
            .put("originalViewError", diffJson(baselineError))
            .put("extendedViewError", diffJson(repairError))
            .put("lastSiblingMatches", siblingMatches)
            .put("itemColorsPresent", contentPresent)
            .put("repairVerified", isolated && repairStable && sourceHeld.any == 0 && siblingMatches && contentPresent &&
                repairError.over20 < baselineError.over20))
        placement.put(observation)
    }
    note.put("rowPlacementAtFixedHeight", placement)
    note.put("arms", armNotes)
    return note
}

private fun centerHasColor(bitmap: Bitmap, rect: JSONObject, color: Int): Boolean {
    val width = rect.getInt("width")
    val height = rect.getInt("height")
    val x = rect.getInt("x") + width / 2
    val y = rect.getInt("y") + height / 2
    return width > 0 && height > 0 && x in 0 until bitmap.width && y in 0 until bitmap.height &&
        bitmap.getPixel(x, y) == color
}

private fun sameBounds(source: JSONObject, target: JSONObject, item: String): Boolean {
    val left = source.getJSONObject(item)
    val right = target.getJSONObject(item)
    return left.getInt("width") > 0 && left.getInt("height") > 0 &&
        listOf("x", "y", "width", "height").all { left.getInt(it) == right.getInt(it) }
}

private fun grade(viewports: JSONArray): JSONObject {
    val grade = JSONObject().put("candidate", false).put("reason", "no viewport")
    if (viewports.length() == 0) return grade
    var paired = true
    var repeats = true
    var negatives = true
    var candidateMoves = true
    var rowMovesCompose = true
    var rowHoldsView = true
    var isolatedAtBothHeights = viewports.length() == 2
    val measuredSizes = mutableSetOf<Pair<Int, Int>>()
    var extendedRepair = true
    for (index in 0 until viewports.length()) {
        val viewport = viewports.getJSONObject(index)
        measuredSizes.add(viewport.getInt("width") to viewport.getInt("height"))
        val placement = viewport.getJSONArray("rowPlacementAtFixedHeight")
        if (placement.length() != 2 || (0 until placement.length()).any {
                !placement.getJSONObject(it).getBoolean("placementLossIsolated")
            }) isolatedAtBothHeights = false
        if (placement.length() != 2 || (0 until placement.length()).any {
                !placement.getJSONObject(it).getJSONObject("rowSpanRepair").getBoolean("repairVerified")
            }) extendedRepair = false
        val arms = viewport.getJSONArray("arms")
        val byName = (0 until arms.length()).map { arms.getJSONObject(it) }.associateBy { it.getString("name") }
        for (name in listOf("authored", "negative", "unseen", "candidate")) {
            val arm = byName.getValue(name)
            for (toolkit in listOf("compose", "view")) {
                if (arm.getJSONObject(toolkit + "Repeat").getInt("deltaOver20") != 0 ||
                    arm.getJSONObject("nonblank").getInt(toolkit) <= 20) repeats = false
            }
            if (name != "candidate" && (!arm.getBoolean("withinComposeRepeat") ||
                    !listOf("span", "b", "c").all {
                        sameBounds(arm.getJSONObject("composeRects"), arm.getJSONObject("viewRects"), it)
                    })) paired = false
        }
        for (toolkit in listOf("composeRects", "viewRects")) {
            val one = byName.getValue("negative").getJSONObject(toolkit).getJSONObject("c").getInt("width")
            val two = byName.getValue("unseen").getJSONObject(toolkit).getJSONObject("c").getInt("width")
            if (one <= 0 || two != 2 * one) paired = false
        }
        val negative = viewport.getJSONObject("negative")
        if (negative.getJSONObject("compose").getInt("deltaOver20") == 0 || negative.getJSONObject("view").getInt("deltaOver20") == 0) negatives = false
        val candidate = viewport.getJSONObject("candidateSpan")
        if (candidate.getJSONObject("viewAgainstNegative").getInt("deltaOver0") != 0) candidateMoves = false
        if (candidate.getJSONObject("viewAgainstAuthored").getInt("deltaOver20") == 0) candidateMoves = false
        if (candidate.getJSONObject("composeAgainstAuthored").getInt("deltaOver0") != 0) candidateMoves = false
        val row = viewport.getJSONObject("rowSpan")
        if (row.getJSONObject("composeAgainstAuthored").getInt("deltaOver20") == 0) rowMovesCompose = false
        if (row.getJSONObject("viewAgainstAuthored").getInt("deltaOver20") != 0) rowHoldsView = false
    }
    val bothSizes = viewports.length() == 2 && measuredSizes == setOf(390 to 844, 1440 to 920)
    val columnPair = bothSizes && paired && repeats && negatives && candidateMoves
    return grade
        .put("jointColumnSpanAndWidthControl", columnPair)
        .put("repeatsHeld", repeats)
        .put("negativeSeparated", negatives)
        .put("candidateOnlySpanMovedView", candidateMoves)
        .put("placementLossAtBothHeightsAndWidths", isolatedAtBothHeights && bothSizes)
        .put("extendedRepairAtBothHeightsAndWidths", extendedRepair && bothSizes && columnPair)
        .put("rowSpanMovedCompose", rowMovesCompose)
        .put("rowSpanLeftView", rowHoldsView)
        .put("candidate", false)
        .put(
            "reason",
            if (!columnPair) "joint column-span and width control inconclusive"
            else "joint column-span and width control held; the baseline registry omits rowSpan",
        )
}

private fun GridSourceTest.drawCompose(widthPx: Int, heightPx: Int): Bitmap {
    val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
    val composeView = content.getChildAt(0)
    composeView.measure(
        View.MeasureSpec.makeMeasureSpec(widthPx, View.MeasureSpec.EXACTLY),
        View.MeasureSpec.makeMeasureSpec(heightPx, View.MeasureSpec.EXACTLY),
    )
    composeView.layout(0, 0, widthPx, heightPx)
    composeRule.waitForIdle()
    val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
    val canvas = Canvas(bitmap)
    canvas.drawColor(AndroidColor.WHITE)
    composeView.draw(canvas)
    return bitmap
}
