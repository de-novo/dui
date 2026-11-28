package sh.dui.clipisolate

import android.content.Context
import android.graphics.Canvas
import android.view.View
import android.widget.FrameLayout

/**
 * Full-viewport child of the original root.
 * The root keeps its default clipChildren, so this host is sized to the viewport
 * and the root's child-frame clip does not cut overflow inside it.
 * clipChildren stays false: the framework flag clips each child to that child's
 * own frame, which is the loss this host exists to avoid.
 */
internal class FullViewportHost(context: Context) : FrameLayout(context) {
    init {
        clipChildren = false
        clipToPadding = false
        setWillNotDraw(false)
    }
}

/**
 * Reusable internal host. clipChildren stays false even when the owner asks for
 * a bounds clip. An explicit rectangle in this host's own coordinates supplies
 * that clip. dispatch-draw wraps every child draw. draw-child applies the same
 * rectangle at each drawChild call. "none" lets children paint outside this frame.
 */
internal class UnboundedChildHost(context: Context) : FrameLayout(context) {
    var clipMode: String = "none"

    init {
        clipChildren = false
        clipToPadding = false
        setWillNotDraw(false)
    }

    override fun dispatchDraw(canvas: Canvas) {
        if (clipMode != "dispatch-draw") {
            super.dispatchDraw(canvas)
            return
        }
        val save = canvas.save()
        try {
            canvas.clipRect(0f, 0f, width.toFloat(), height.toFloat())
            super.dispatchDraw(canvas)
        } finally {
            canvas.restoreToCount(save)
        }
    }

    override fun drawChild(canvas: Canvas, child: View, drawingTime: Long): Boolean {
        if (clipMode != "draw-child") return super.drawChild(canvas, child, drawingTime)
        val save = canvas.save()
        try {
            canvas.clipRect(0f, 0f, width.toFloat(), height.toFloat())
            return super.drawChild(canvas, child, drawingTime)
        } finally {
            canvas.restoreToCount(save)
        }
    }
}
