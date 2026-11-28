package sh.dui.fieldreplay

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Color as AndroidColor
import android.graphics.Paint
import android.view.ViewGroup
import androidx.activity.ComponentActivity
import androidx.compose.ui.graphics.asAndroidBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.test.captureToImage
import androidx.compose.ui.test.junit4.createAndroidComposeRule
import androidx.compose.ui.test.onRoot
import java.io.File
import java.security.MessageDigest
import kotlin.math.min
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * Compose reads the authored source values. View reads a separately parsed plan.fields object.
 * The candidate arm edits only that plan object. The reference composition is left on the source.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33])
class IndependentTest {
    @get:Rule val composeRule = createAndroidComposeRule<ComponentActivity>()

    @Test fun independentSources() {
        val out = File(System.getProperty("fieldindependent.out") ?: "evidence")
        out.mkdirs()
        val plan = JSONObject(File(System.getProperty("fieldindependent.plan") ?: "evidence/plan.json").readText())
        val report = JSONObject()
        val rowsOut = JSONArray()
        val errors = JSONArray()
        report.put("rows", rowsOut)
        try {
            report.put("oracle", oracle())
            report.put("nativeProbe", nativeProbe(out))
            report.put("authoredBeforeCompile", plan.getBoolean("authoredBeforeCompile"))
            report.put("omitted", plan.getJSONObject("omitted"))
            val foundationGrid = loadable("androidx.compose.foundation.layout.GridKt")
            report.put(
                "classpath",
                JSONObject()
                    .put("foundationGrid", foundationGrid)
                    .put("lazyVerticalGrid", loadable("androidx.compose.foundation.lazy.grid.LazyGridDslKt"))
                    .put("lazyVerticalGridUsedAsReference", false)
                    .put("material3TextField", loadable("androidx.compose.material3.TextFieldKt"))
                    .put("material3Button", loadable("androidx.compose.material3.ButtonKt")),
            )
            if (foundationGrid) {
                errors.put("androidx.compose.foundation.layout.GridKt loaded. The 13th row needs that non-lazy Grid and was not drawn. LazyVerticalGrid is not a substitute.")
            }
            val holder = ReplayHolder()
            val mark = markBitmap(plan.getJSONObject("visuals").getJSONObject("scale-image").getJSONObject("mark"))
            writePng(mark, File(out, "mark.png"))
            holder.mark = mark.asImageBitmap()
            composeRule.setContent { ComposeReference(holder) }
            val sourcePlates = mutableListOf<Plate>()
            val candidatePlates = mutableListOf<Plate>()
            val negativePlates = mutableListOf<Plate>()
            val rows = plan.getJSONArray("rows")
            val visuals = plan.getJSONObject("visuals")
            for (index in 0 until rows.length()) {
                val row = rows.getJSONObject(index)
                rowsOut.put(measureRow(out, plan, row, visuals, holder, mark, index, sourcePlates, candidatePlates, negativePlates, errors))
                println("field-independent ${row.getString("id")} errors=${errors.length()}")
            }
            writePlates(out, "plate-source-native", sourcePlates)
            writePlates(out, "plate-candidate-native", candidatePlates)
            writePlates(out, "plate-source-negative", negativePlates)
            report.put("status", if (errors.length() == 0) "recorded" else "recorded-with-errors")
            report.put("errors", errors)
            report.put("rowCount", rowsOut.length())
        } catch (thrown: Throwable) {
            report.put("status", "failed")
            report.put("error", "${thrown.javaClass.name}: ${thrown.message}")
            report.put("stack", thrown.stackTraceToString())
            throw thrown
        } finally {
            File(out, "results.json").writeText(report.toString(2) + "\n")
            println("field-independent status=${report.optString("status")} rows=${rowsOut.length()} errors=${errors.length()}")
        }
        if (errors.length() > 0) throw AssertionError(errors.toString(2))
    }

    private fun measureRow(
        out: File,
        plan: JSONObject,
        row: JSONObject,
        visuals: JSONObject,
        holder: ReplayHolder,
        mark: Bitmap,
        index: Int,
        sourcePlates: MutableList<Plate>,
        candidatePlates: MutableList<Plate>,
        negativePlates: MutableList<Plate>,
        errors: JSONArray,
    ): JSONObject {
        val id = row.getString("id")
        val sourceOperation = row.getString("sourceOperation")
        val viewOperation = row.getString("viewOperation")
        if (sourceOperation == viewOperation) errors.put("$id source operation collapsed into the view operation")
        val visual = JSONObject(visuals.getJSONObject(viewOperation).toString())
        val source = JSONObject(row.getJSONObject("source").toString())
        val negative = JSONObject(row.getJSONObject("sourceNegative").toString())
        val nativeFields = JSONObject(row.getJSONObject("nativePlan").getJSONObject("fields").toString())
        val candidateFields = JSONObject(row.getJSONObject("candidatePlan").getJSONObject("fields").toString())
        if (System.identityHashCode(source) == System.identityHashCode(nativeFields) ||
            System.identityHashCode(source) == System.identityHashCode(candidateFields) ||
            System.identityHashCode(nativeFields) == System.identityHashCode(candidateFields)
        ) {
            errors.put("$id plan objects were not distinct")
        }
        if (candidateFields.toString() == source.toString() || candidateFields.toString() == nativeFields.toString()) {
            errors.put("$id candidate plan.fields is not an unseen edit")
        }
        if (negative.toString() == source.toString()) errors.put("$id source-negative repeats the authored source")
        val viewports = plan.getJSONArray("viewports")
        val viewportNotes = JSONArray()
        val label = "%02d %s".format(index + 1, id)
        for (viewportIndex in 0 until viewports.length()) {
            val viewport = viewports.getJSONObject(viewportIndex)
            val width = viewport.getInt("width")
            val height = viewport.getInt("height")
            show(holder, sourceOperation, source, visual, width, height)
            val (sourceA, sourceKind) = capturePair(holder, width, height)
            val sourceUsed = holder.composeUsed.toList()
            writePair(out, "source-$id-$width", sourceA)
            val nativeA = drawPair(out, "native-$id-$width", viewOperation, nativeFields, visual, mark, width, height)
            val referenceDuringCandidate = holder.fieldsJson
            if (referenceDuringCandidate == candidateFields.toString()) errors.put("$id candidate text was given to the reference")
            val candidateA = drawPair(out, "candidate-$id-$width", viewOperation, candidateFields, visual, mark, width, height)
            if (holder.fieldsJson != referenceDuringCandidate) errors.put("$id candidate draw changed the reference input")
            if (holder.operation != sourceOperation) errors.put("$id reference operation changed during the candidate draw")
            val (stillA, _) = capturePair(holder, width, height)
            val stillUsed = holder.composeUsed.toList()
            writePair(out, "reference-still-$id-$width", stillA)
            show(holder, sourceOperation, negative, visual, width, height)
            val (negativeA, negativeKind) = capturePair(holder, width, height)
            val negativeUsed = holder.composeUsed.toList()
            writePair(out, "negative-$id-$width", negativeA)
            val counts = JSONObject()
                .put("frame", JSONObject().put("width", sourceA.first.width).put("height", sourceA.first.height).put("pixels", sourceA.first.width * sourceA.first.height))
                .put("sourceRepeat", whole(sourceA.first, sourceA.second, "$id source@$width", errors))
                .put("nativeRepeat", whole(nativeA.first, nativeA.second, "$id native@$width", errors))
                .put("candidateRepeat", whole(candidateA.first, candidateA.second, "$id candidate@$width", errors))
                .put("sourceNegativeRepeat", whole(negativeA.first, negativeA.second, "$id source-negative@$width", errors))
                .put("referenceStillRepeat", whole(stillA.first, stillA.second, "$id reference-still@$width", errors))
                .put("referenceAfterCandidate", diffJson(compare(sourceA.first, stillA.first)))
                .put("sourceNative", diffJson(compare(sourceA.first, nativeA.first)))
                .put("candidateNative", diffJson(compare(candidateA.first, nativeA.first)))
                .put("sourceNegativeSource", diffJson(compare(negativeA.first, sourceA.first)))
            val still = compare(sourceA.first, stillA.first)
            val moved = compare(candidateA.first, nativeA.first)
            val visible = compare(negativeA.first, sourceA.first)
            if (still.maxDelta != 0 || still.over20 != 0) errors.put("$id@$width plan-only edit moved the reference max=${still.maxDelta} over20=${still.over20}")
            if (moved.over20 == 0) errors.put("$id@$width plan-only edit did not move candidate pixels")
            if (visible.over20 == 0) errors.put("$id@$width source-negative was not visible on the reference")
            if (still.area != sourceA.first.width * sourceA.first.height) errors.put("$id@$width reference compare was not the whole frame")
            if (moved.area != nativeA.first.width * nativeA.first.height) errors.put("$id@$width candidate compare was not the whole frame")
            viewportNotes.put(
                JSONObject()
                    .put("width", width)
                    .put("height", height)
                    .put("density", composeRule.density.density.toDouble())
                    .put("composeKind", sourceKind)
                    .put("sourceNegativeKind", negativeKind)
                    .put("counts", counts)
                    .put("nonblank", JSONObject()
                        .put("source", nonblank(sourceA.first))
                        .put("native", nonblank(nativeA.first))
                        .put("candidate", nonblank(candidateA.first))
                        .put("sourceNegative", nonblank(negativeA.first)))
                    .put("usedByReference", JSONArray(sourceUsed))
                    .put("usedByReferenceAfterCandidate", JSONArray(stillUsed))
                    .put("usedBySourceNegative", JSONArray(negativeUsed))
                    .put("usedByNative", JSONArray(nativeA.third))
                    .put("usedByCandidate", JSONArray(candidateA.third)),
            )
            sourcePlates.add(Plate(label, width, listOf("source" to thumb(sourceA.first), "native" to thumb(nativeA.first))))
            candidatePlates.add(Plate(label, width, listOf("candidate" to thumb(candidateA.first), "native" to thumb(nativeA.first))))
            negativePlates.add(Plate(label, width, listOf("source-negative" to thumb(negativeA.first), "source" to thumb(sourceA.first))))
            recycle(sourceA, nativeA, candidateA, stillA, negativeA)
        }
        return JSONObject()
            .put("id", id)
            .put("sourceOperation", sourceOperation)
            .put("viewOperation", viewOperation)
            .put("varied", row.getString("varied"))
            .put("sourceNegativeField", row.getString("sourceNegativeField"))
            .put("assertion", row.getString("assertion"))
            .put("cause", row.getJSONObject("cause"))
            .put("referenceControl", if (row.isNull("referenceControl")) JSONObject.NULL else row.get("referenceControl"))
            .put("inputs", row.getJSONObject("inputs"))
            .put("fieldSha256", JSONObject()
                .put("source", sha256(source.toString()))
                .put("sourceNegative", sha256(negative.toString()))
                .put("nativePlan", sha256(nativeFields.toString()))
                .put("candidatePlan", sha256(candidateFields.toString())))
            .put("viewports", viewportNotes)
    }

    private fun show(holder: ReplayHolder, operation: String, values: JSONObject, visuals: JSONObject, width: Int, height: Int) {
        holder.placed.clear()
        holder.clicks = 0
        holder.hold = null
        holder.operation = operation
        holder.fieldsJson = values.toString()
        holder.visualsJson = visuals.toString()
        holder.logicalW = width
        holder.logicalH = height
    }

    private fun capturePair(holder: ReplayHolder, width: Int, height: Int): Pair<Pair<Bitmap, Bitmap>, String> {
        holder.tick += 1
        composeRule.waitForIdle()
        val (first, kind) = capture(width, height)
        val used = holder.composeUsed.toList()
        holder.composeUsed = used
        holder.tick += 1
        composeRule.waitForIdle()
        val (second, _) = capture(width, height)
        return (first to second) to kind
    }

    private fun capture(expectedW: Int, expectedH: Int): Pair<Bitmap, String> {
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

    private fun drawCompose(widthPx: Int, heightPx: Int): Bitmap {
        val content = composeRule.activity.findViewById<ViewGroup>(android.R.id.content)
        val composeView = content.getChildAt(0)
        composeView.measure(
            android.view.View.MeasureSpec.makeMeasureSpec(widthPx, android.view.View.MeasureSpec.EXACTLY),
            android.view.View.MeasureSpec.makeMeasureSpec(heightPx, android.view.View.MeasureSpec.EXACTLY),
        )
        composeView.layout(0, 0, widthPx, heightPx)
        composeRule.waitForIdle()
        val bitmap = Bitmap.createBitmap(widthPx, heightPx, Bitmap.Config.ARGB_8888)
        val canvas = Canvas(bitmap)
        canvas.drawColor(AndroidColor.WHITE)
        composeView.draw(canvas)
        return bitmap
    }

    private fun drawPair(
        out: File,
        name: String,
        operation: String,
        fields: JSONObject,
        visuals: JSONObject,
        mark: Bitmap,
        width: Int,
        height: Int,
    ): Triple<Bitmap, Bitmap, List<String>> {
        val parsed = JSONObject(fields.toString())
        val first = drawView(composeRule.activity, operation, PlanFields(parsed), visuals, mark, width, height)
        val second = drawView(composeRule.activity, operation, PlanFields(JSONObject(fields.toString())), visuals, mark, width, height)
        writePng(first.bitmap, File(out, "$name-a.png"))
        writePng(second.bitmap, File(out, "$name-b.png"))
        return Triple(first.bitmap, second.bitmap, first.used)
    }

    private fun writePair(out: File, name: String, pair: Pair<Bitmap, Bitmap>) {
        writePng(pair.first, File(out, "$name-a.png"))
        writePng(pair.second, File(out, "$name-b.png"))
    }

    private fun whole(left: Bitmap, right: Bitmap, label: String, errors: JSONArray): JSONObject {
        val diff = compare(left, right)
        if (left.width != right.width || left.height != right.height) errors.put("$label repeat sizes differ")
        if (diff.maxDelta != 0 || diff.over20 != 0) errors.put("$label repeat moved max=${diff.maxDelta} over20=${diff.over20}")
        if (diff.area != left.width * left.height) errors.put("$label repeat was not the whole frame")
        return diffJson(diff)
    }
}

private fun thumb(bitmap: Bitmap): Bitmap {
    val crop = Bitmap.createBitmap(bitmap, 0, 0, min(220, bitmap.width), min(130, bitmap.height))
    val copy = crop.copy(Bitmap.Config.ARGB_8888, false)
    if (crop !== bitmap && crop !== copy) crop.recycle()
    return copy
}

private fun recycle(vararg groups: Any) {
    for (group in groups) {
        when (group) {
            is Pair<*, *> -> {
                (group.first as? Bitmap)?.recycle()
                (group.second as? Bitmap)?.recycle()
            }
            is Triple<*, *, *> -> {
                (group.first as? Bitmap)?.recycle()
                (group.second as? Bitmap)?.recycle()
            }
        }
    }
}

private fun sha256(text: String): String {
    val digest = MessageDigest.getInstance("SHA-256").digest(text.toByteArray())
    return digest.joinToString("") { "%02x".format(it) }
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
        canvas.drawRect(
            bar.getInt("x").toFloat(),
            bar.getInt("y").toFloat(),
            (bar.getInt("x") + bar.getInt("width")).toFloat(),
            (bar.getInt("y") + bar.getInt("height")).toFloat(),
            paint,
        )
    }
    return bitmap
}
