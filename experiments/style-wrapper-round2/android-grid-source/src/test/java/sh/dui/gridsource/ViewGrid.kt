package sh.dui.gridsource

import android.app.Activity
import android.graphics.Color as AndroidColor
import android.view.View
import android.widget.FrameLayout
import android.widget.GridLayout
import org.json.JSONArray
import org.json.JSONObject

/** Records each top-level lowered field the View drawer reads. */
internal class PlanFields(private val raw: JSONObject) {
    val used: MutableList<String> = mutableListOf()

    private fun mark(name: String) {
        if (name !in used) used += name
    }

    fun int(name: String): Int {
        mark(name)
        return raw.getInt(name)
    }

    fun array(name: String): JSONArray {
        mark(name)
        return raw.getJSONArray(name)
    }

    fun optionalObject(name: String): JSONObject? = if (raw.has(name)) obj(name) else null

    fun obj(name: String): JSONObject {
        mark(name)
        return raw.getJSONObject(name)
    }
}

internal fun drawGrid(activity: Activity, fields: PlanFields, visuals: JSONObject, widthPx: Int, heightPx: Int, density: Float): Drawn {
    val tracks = fields.int("tracks")
    val items = fields.array("items")
    val spans = fields.obj("spans")
    val rowSpans = fields.optionalObject("rowSpan")
    val rowSpecs = JSONObject()
    val cell = visuals.getJSONObject("cell")
    val itemWidths = visuals.getJSONObject("itemWidthCells")
    val itemHeights = visuals.getJSONObject("itemHeightCells")
    val colors = visuals.getJSONObject("colors")
    val origin = visuals.getJSONObject("origin")
    val cellW = px(cell.getDouble("width"), density)
    val cellH = px(cell.getDouble("height"), density)
    val originX = px(origin.getDouble("x"), density)
    val originY = px(origin.getDouble("y"), density)
    val root = FrameLayout(activity)
    root.setBackgroundColor(AndroidColor.WHITE)
    val grid = GridLayout(activity)
    grid.columnCount = tracks
    val named = linkedMapOf<String, View>()
    val rects = JSONObject()
    for (index in 0 until items.length()) {
        val name = items.getString(index)
        val span = if (spans.has(name)) spans.getInt(name) else 1
        val rowSpan = if (rowSpans != null && rowSpans.has(name)) rowSpans.getInt(name) else 1
        rowSpecs.put(name, rowSpan)
        val child = View(activity)
        child.setBackgroundColor(androidColor(if (colors.has(name)) colors.getString(name) else "#000000"))
        val params = GridLayout.LayoutParams(
            GridLayout.spec(GridLayout.UNDEFINED, rowSpan),
            GridLayout.spec(GridLayout.UNDEFINED, span),
        )
        params.width = cellW * itemWidths.optInt(name, span)
        params.height = cellH * itemHeights.optInt(name, 1)
        grid.addView(child, params)
        named[name] = child
    }
    val gridParams = FrameLayout.LayoutParams(FrameLayout.LayoutParams.WRAP_CONTENT, FrameLayout.LayoutParams.WRAP_CONTENT)
    gridParams.leftMargin = originX
    gridParams.topMargin = originY
    root.addView(grid, gridParams)
    val bitmap = render(root, widthPx, heightPx)
    for ((name, child) in named) rects.put(name, rectJson(relativeTo(root, child)))
    val meta = JSONObject()
        .put("operation", "grid-layout")
        .put("tracks", tracks)
        .put("spans", spans)
        .put("rowSpecs", rowSpecs)
        .put("rects", rects)
        .put("used", JSONArray(fields.used))
    return Drawn(bitmap, meta, named, fields.used.toList())
}
