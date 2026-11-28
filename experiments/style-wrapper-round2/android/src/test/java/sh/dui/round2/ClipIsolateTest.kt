// Not executed on bx_yvwx9hk6. Nothing this test prints is evidence.
package sh.dui.round2

import android.graphics.Color as AndroidColor
import android.view.Gravity
import android.view.View
import android.widget.FrameLayout
import androidx.activity.ComponentActivity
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
        val child = androidColor("#921c36")
        for (rootClip in arrayOf(false, true)) {
            for (stageClip in arrayOf(false, true)) {
                val bitmap = draw(rootClip, stageClip, null, null)
                println("neg root=$rootClip stage=$stageClip ink=${countColor(bitmap, child)}")
            }
        }
        for (rootClip in arrayOf(false, true)) {
            for (ancestorClip in arrayOf(false, true)) {
                for (innerClip in arrayOf(false, true)) {
                    val bitmap = draw(rootClip, ancestorClip, innerClip, true)
                    val outside = countColorOutside(bitmap, child, intArrayOf(10, 10, 180, 110))
                    println("mix root=$rootClip ancestor=$ancestorClip inner=$innerClip ink=${countColor(bitmap, child)} outside=$outside")
                }
            }
        }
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
