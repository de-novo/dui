// Geometry and toggle loops copied from
// experiments/style-wrapper-round2/android/src/test/java/sh/dui/round2/ClipIsolateTest.kt.
// This run executes them. The original file is left unchanged.
package sh.dui.clipisolate

import android.graphics.Color as AndroidColor
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
import java.io.File
import org.json.JSONArray
import org.json.JSONObject
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(sdk = [33])
class ClipIsolateTest {
    @Test fun isolate() {
        val rows = JSONArray()
        val child = androidColor("#921c36")
        for (rootClip in arrayOf(false, true)) {
            for (stageClip in arrayOf(false, true)) {
                val bitmap = draw(rootClip, stageClip, null, null)
                val ink = countColor(bitmap, child)
                println("neg root=$rootClip stage=$stageClip ink=$ink")
                rows.put(
                    JSONObject()
                        .put("tree", "negative-origin")
                        .put("rootClip", rootClip)
                        .put("stageClip", stageClip)
                        .put("ink", ink),
                )
            }
        }
        for (rootClip in arrayOf(false, true)) {
            for (ancestorClip in arrayOf(false, true)) {
                for (innerClip in arrayOf(false, true)) {
                    val bitmap = draw(rootClip, ancestorClip, innerClip, true)
                    val outside = countColorOutside(bitmap, child, intArrayOf(10, 10, 180, 110))
                    val ink = countColor(bitmap, child)
                    println("mix root=$rootClip ancestor=$ancestorClip inner=$innerClip ink=$ink outside=$outside")
                    rows.put(
                        JSONObject()
                            .put("tree", "nested-mixed")
                            .put("rootClip", rootClip)
                            .put("ancestorClip", ancestorClip)
                            .put("innerClip", innerClip)
                            .put("ink", ink)
                            .put("outside", outside),
                    )
                }
            }
        }
        val out = File(System.getProperty("clip.out") ?: "evidence")
        out.mkdirs()
        val document = JSONObject().put("rows", rows).put("checks", isolateChecks(rows))
        File(out, "isolate-toggles.json").writeText(document.toString(2) + "\n")
    }

    private fun draw(rootClip: Boolean, stageOrAncestor: Boolean, innerClip: Boolean?, nested: Boolean?): android.graphics.Bitmap {
        val activity = Robolectric.buildActivity(ComponentActivity::class.java).setup().get()
        val root = FrameLayout(activity)
        root.clipChildren = rootClip
        root.setBackgroundColor(AndroidColor.WHITE)
        if (innerClip == null) {
            val stage = FrameLayout(activity)
            stage.clipChildren = stageOrAncestor
            stage.setBackgroundColor(androidColor("#e7e1d6"))
            val badge = View(activity)
            badge.setBackgroundColor(androidColor("#921c36"))
            val badgeParams = FrameLayout.LayoutParams(36, 20)
            badgeParams.leftMargin = -24
            badgeParams.topMargin = -16
            badgeParams.gravity = Gravity.TOP or Gravity.START
            stage.addView(badge, badgeParams)
            val stageParams = FrameLayout.LayoutParams(160, 90)
            stageParams.leftMargin = 28
            stageParams.topMargin = 18
            stageParams.gravity = Gravity.TOP or Gravity.START
            root.addView(stage, stageParams)
        } else {
            val ancestor = FrameLayout(activity)
            ancestor.clipChildren = stageOrAncestor
            ancestor.setBackgroundColor(androidColor("#c4b8a4"))
            val inner = FrameLayout(activity)
            inner.clipChildren = innerClip
            inner.setBackgroundColor(androidColor("#e7e1d6"))
            val badge = View(activity)
            badge.setBackgroundColor(androidColor("#921c36"))
            val badgeParams = FrameLayout.LayoutParams(36, 20)
            badgeParams.leftMargin = -24
            badgeParams.topMargin = -16
            badgeParams.gravity = Gravity.TOP or Gravity.START
            inner.addView(badge, badgeParams)
            val innerParams = FrameLayout.LayoutParams(100, 60)
            innerParams.leftMargin = 20
            innerParams.topMargin = 16
            innerParams.gravity = Gravity.TOP or Gravity.START
            ancestor.addView(inner, innerParams)
            val ancestorParams = FrameLayout.LayoutParams(180, 110)
            ancestorParams.leftMargin = 10
            ancestorParams.topMargin = 10
            ancestorParams.gravity = Gravity.TOP or Gravity.START
            root.addView(ancestor, ancestorParams)
        }
        return render(root, 390, 844)
    }
}

private fun isolateChecks(rows: JSONArray): JSONObject {
    fun neg(root: Boolean, stage: Boolean): Int = rowInk(rows, "negative-origin") {
        it.getBoolean("rootClip") == root && it.getBoolean("stageClip") == stage
    }
    fun mix(root: Boolean, ancestor: Boolean, inner: Boolean): JSONObject = (0 until rows.length())
        .map { rows.getJSONObject(it) }
        .first {
            it.getString("tree") == "nested-mixed" &&
                it.getBoolean("rootClip") == root &&
                it.getBoolean("ancestorClip") == ancestor &&
                it.getBoolean("innerClip") == inner
        }
    val ownedOff = neg(true, false)
    val ownedOn = neg(true, true)
    val mixOwnedOff = JSONObject(mix(true, true, false).toString())
    val mixOwnedOn = JSONObject(mix(true, true, true).toString())
    return JSONObject()
        .put("negativeRootClipsStageFalse", ownedOff)
        .put("negativeRootClipsStageTrue", ownedOn)
        .put("stageToggleChangesInkWhileRootClips", ownedOff != ownedOn)
        .put("negativeInkWhenRootDoesNotClip", neg(false, false))
        .put("negativeStageTrueStillFullWhenRootOpen", neg(false, true))
        .put("mixInnerToggleChangesInkWhileRootAndAncestorClip", mixOwnedOff.getInt("ink") != mixOwnedOn.getInt("ink"))
        .put("mixInnerOffWhileRootAndAncestorClip", mixOwnedOff)
        .put("mixInnerOnWhileRootAndAncestorClip", mixOwnedOn)
        .put("mixAncestorOpenRootClips", JSONObject(mix(true, false, false).toString()))
        .put("mixRootOpenAncestorClips", JSONObject(mix(false, true, false).toString()))
        .put("mixRootOpenAncestorOpen", JSONObject(mix(false, false, false).toString()))
}

private fun rowInk(rows: JSONArray, tree: String, accept: (JSONObject) -> Boolean): Int {
    for (index in 0 until rows.length()) {
        val row = rows.getJSONObject(index)
        if (row.getString("tree") == tree && accept(row)) return row.getInt("ink")
    }
    throw IllegalStateException("missing $tree row")
}
