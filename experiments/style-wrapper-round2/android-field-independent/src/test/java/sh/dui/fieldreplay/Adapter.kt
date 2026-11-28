package sh.dui.fieldreplay

import android.graphics.Bitmap
import android.graphics.Canvas
import android.graphics.Paint
import android.graphics.drawable.ColorDrawable
import android.text.SpannableStringBuilder
import android.text.style.ReplacementSpan
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.ViewGroup
import android.widget.Button
import android.widget.EditText
import android.widget.FrameLayout
import android.widget.GridLayout
import android.widget.HorizontalScrollView
import android.widget.ImageView
import android.widget.LinearLayout
import android.widget.ScrollView
import android.widget.TextView
import androidx.activity.ComponentActivity
import org.json.JSONArray
import org.json.JSONObject

/**
 * View replay. Inputs are the lowered operation, the plan fields, and the fixed visuals.
 * Fixture ids, negative flags, and measured pixels are not inputs.
 */
internal fun drawView(
    activity: ComponentActivity,
    operation: String,
    fields: PlanFields,
    visuals: JSONObject,
    mark: Bitmap?,
    width: Int,
    height: Int,
): Drawn {
    val density = activity.resources.displayMetrics.density
    val root = FrameLayout(activity)
    root.setBackgroundColor(android.graphics.Color.WHITE)
    val named = linkedMapOf<String, View>()
    val meta = JSONObject().put("operation", operation).put("density", density.toDouble())
    val clicks = JSONObject().put("fired", 0)
    var afterLayout: () -> Unit = {}
    when (operation) {
        "vertical-layout" -> {
            val column = LinearLayout(activity)
            column.orientation = LinearLayout.VERTICAL
            val spacing = fields.int("spacing")
            val children = fields.array("children")
            addNodes(activity, column, children, visuals, named, density, spacing, vertical = true)
            root.addView(column, frame(visuals.getJSONObject("origin"), LinearLayout.LayoutParams.WRAP_CONTENT, LinearLayout.LayoutParams.WRAP_CONTENT, density))
            meta.put("spacing", spacing)
        }
        "styled-text" -> {
            val view = TextView(activity)
            val runs = fields.array("runs")
            val direction = fields.string("direction")
            view.text = spannableRuns(runs, visuals, density)
            view.setTextColor(androidColor(visuals.getString("color")))
            view.textSize = visuals.getDouble("textSizeSp").toFloat()
            view.textDirection = if (direction == "rtl") View.TEXT_DIRECTION_RTL else View.TEXT_DIRECTION_LTR
            root.addView(view, frame(visuals.getJSONObject("origin"), px(visuals.getDouble("width"), density), LinearLayout.LayoutParams.WRAP_CONTENT, density))
            named["runs"] = view
            meta.put("runCount", runs.length()).put("direction", direction).put("span", "ReplacementSpan")
        }
        "linear-layout" -> {
            val axis = fields.string("axis")
            val spacing = fields.int("spacing")
            val row = LinearLayout(activity)
            row.orientation = if (axis == "horizontal") LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            meta.put("axisMapped", axis == "horizontal" || axis == "vertical").put("axis", axis).put("spacing", spacing)
            addNodes(activity, row, fields.array("children"), visuals, named, density, spacing, vertical = axis != "horizontal")
            val rowWidth = px(visuals.getJSONObject("row").getDouble("width"), density)
            root.addView(row, frame(visuals.getJSONObject("origin"), rowWidth, LinearLayout.LayoutParams.WRAP_CONTENT, density))
        }
        "grid-layout" -> {
            val tracks = fields.int("tracks")
            val items = fields.array("items")
            val spans = fields.obj("spans")
            val grid = GridLayout(activity)
            grid.columnCount = tracks
            val cell = visuals.getJSONObject("cell")
            val colors = visuals.getJSONObject("colors")
            for (index in 0 until items.length()) {
                val name = items.getString(index)
                val span = if (spans.has(name)) spans.getInt(name) else 1
                val child = View(activity)
                child.setBackgroundColor(androidColor(if (colors.has(name)) colors.getString(name) else "#000000"))
                val params = GridLayout.LayoutParams(GridLayout.spec(GridLayout.UNDEFINED), GridLayout.spec(GridLayout.UNDEFINED, span))
                params.width = px(cell.getDouble("width") * span, density)
                params.height = px(cell.getDouble("height"), density)
                grid.addView(child, params)
                named[name] = child
            }
            val frameBox = visuals.getJSONObject("frame")
            root.addView(grid, frame(visuals.getJSONObject("origin"), px(frameBox.getDouble("width"), density), px(frameBox.getDouble("height"), density), density))
            meta.put("tracks", tracks).put("spans", spans)
        }
        "layout-text" -> {
            val text = fields.string("text")
            val font = fields.obj("font")
            val language = fields.string("language")
            val direction = fields.string("direction")
            val view = TextView(activity)
            view.text = text
            view.setTextColor(androidColor(visuals.getString("color")))
            view.textSize = font.getDouble("sizeSp").toFloat()
            view.textLocale = java.util.Locale.forLanguageTag(language)
            view.textDirection = if (direction == "rtl") View.TEXT_DIRECTION_RTL else View.TEXT_DIRECTION_LTR
            val family = font.getString("family")
            meta.put("fontFamily", family).put("fontFamilyApplied", "platform-default").put("textLength", text.length)
            root.addView(
                view,
                frame(visuals.getJSONObject("origin"), px(visuals.getDouble("measureWidth"), density), LinearLayout.LayoutParams.WRAP_CONTENT, density),
            )
            named["run"] = view
        }
        "scale-image" -> {
            val fit = fields.string("fit")
            val asset = fields.string("asset")
            val intrinsic = fields.obj("intrinsicSize")
            val image = ImageView(activity)
            if (mark != null) image.setImageBitmap(mark)
            image.scaleType = scaleType(fit)
            image.adjustViewBounds = false
            val frameBox = visuals.getJSONObject("frame")
            root.addView(image, frame(visuals.getJSONObject("origin"), px(frameBox.getDouble("width"), density), px(frameBox.getDouble("height"), density), density))
            named["image"] = image
            meta.put("asset", asset).put("fit", fit).put("fitMapped", fit == "crop" || fit == "fit" || fit == "fill")
                .put("intrinsicField", intrinsic).put("bitmap", mark?.let { JSONObject().put("width", it.width).put("height", it.height) } ?: JSONObject.NULL)
        }
        "editable-text" -> {
            val value = fields.string("value")
            val hint = fields.string("hint")
            val enabled = fields.bool("enabled")
            val field = EditText(activity)
            field.setText(value)
            field.hint = hint
            field.isEnabled = enabled
            field.textSize = visuals.getDouble("sizeSp").toFloat()
            val frameBox = visuals.getJSONObject("frame")
            root.addView(field, frame(visuals.getJSONObject("origin"), px(frameBox.getDouble("width"), density), px(frameBox.getDouble("height"), density), density))
            named["field"] = field
            meta.put("text", field.text?.toString() ?: "").put("hint", hint).put("enabled", enabled).put("widget", "android.widget.EditText")
        }
        "button" -> {
            val label = fields.string("label")
            val enabled = fields.bool("enabled")
            val action = fields.string("action")
            val button = Button(activity)
            button.text = label
            button.isEnabled = enabled
            button.setOnClickListener { clicks.put("fired", clicks.getInt("fired") + 1).put("action", action) }
            val frameBox = visuals.getJSONObject("frame")
            root.addView(button, frame(visuals.getJSONObject("origin"), px(frameBox.getDouble("width"), density), px(frameBox.getDouble("height"), density), density))
            named["button"] = button
            meta.put("label", label).put("enabled", enabled).put("action", action).put("widget", "android.widget.Button")
                .put("requested", frameBox)
        }
        "scroll-container" -> {
            val axis = fields.string("axis")
            val offset = fields.int("offset")
            val contentHeight = fields.obj("content").getInt("height")
            val scroll: ViewGroup = if (axis == "horizontal") HorizontalScrollView(activity) else ScrollView(activity)
            val content = LinearLayout(activity)
            content.orientation = if (axis == "horizontal") LinearLayout.HORIZONTAL else LinearLayout.VERTICAL
            content.addView(swatch(activity, visuals.getJSONObject("head"), density))
            content.addView(swatch(activity, visuals.getJSONObject("tail"), density))
            scroll.addView(content, ViewGroup.LayoutParams(ViewGroup.LayoutParams.WRAP_CONTENT, ViewGroup.LayoutParams.WRAP_CONTENT))
            val port = visuals.getJSONObject("port")
            val outer = FrameLayout(activity)
            outer.clipChildren = true
            outer.addView(scroll, frame(port, px(port.getDouble("width"), density), px(port.getDouble("height"), density), density))
            val outerBox = visuals.getJSONObject("outer")
            root.addView(outer, frame(visuals.getJSONObject("outerOrigin"), px(outerBox.getDouble("width"), density), px(outerBox.getDouble("height"), density), density))
            named["outer"] = outer
            named["port"] = scroll
            afterLayout = {
                if (axis == "horizontal") (scroll as HorizontalScrollView).scrollTo(px(offset.toDouble(), density), 0)
                else (scroll as ScrollView).scrollTo(0, px(offset.toDouble(), density))
            }
            meta.put("axis", axis).put("offset", offset).put("contentHeight", contentHeight)
                .put("stripeSum", visuals.getJSONObject("head").getInt("height") + visuals.getJSONObject("tail").getInt("height"))
        }
        "resolve-attributes" -> {
            val declarations = fields.array("declarations")
            val scope = fields.string("scope")
            val card = View(activity)
            applyDeclarations(card, declarations, visuals, density)
            val frameBox = visuals.getJSONObject("frame")
            root.addView(card, frame(visuals.getJSONObject("origin"), px(frameBox.getDouble("width"), density), px(frameBox.getDouble("height"), density), density))
            named["card"] = card
            meta.put("scope", scope).put("declarations", declarations)
                .put("toolkitOrder", "unsupported")
                .put("orderNote", "View.setBackground and setPadding paint the same pixels in either order. The background fills the view bounds, including the padding.")
        }
        "resolve-theme" -> {
            val property = fields.string("property")
            val policy = fields.string("policy")
            val inherited = fields.string("inheritedValue")
            val swatch = visuals.getJSONObject("swatch")
            val provided = View(activity)
            val sibling = View(activity)
            val themeColor = resolveTheme(activity, visuals.getString("attribute"))
            provided.setBackgroundColor(inkFor(policy, "provided", inherited, themeColor))
            sibling.setBackgroundColor(inkFor(policy, "sibling", inherited, themeColor))
            val origin = visuals.getJSONObject("origin")
            root.addView(provided, frame(origin, px(swatch.getDouble("width"), density), px(swatch.getDouble("height"), density), density))
            root.addView(
                sibling,
                frame(
                    JSONObject().put("x", origin.getDouble("x")).put("y", visuals.getDouble("siblingY")),
                    px(swatch.getDouble("width"), density),
                    px(swatch.getDouble("height"), density),
                    density,
                ),
            )
            named["provided"] = provided
            named["sibling"] = sibling
            meta.put("property", property).put("policy", policy).put("inheritedValue", inherited)
                .put("themeColor", themeColor).put("widget", "theme-attribute")
        }
        "resolve-dimension" -> {
            val value = fields.int("value")
            val unit = fields.string("unit")
            val reference = fields.string("reference")
            val measures = visuals.getJSONObject("measures")
            val measure = measures.getJSONObject(reference)
            val parentWidth = measure.getInt("width")
            val childWidth = if (unit == "percent") parentWidth * value / 100.0 else Double.NaN
            val origin = visuals.getJSONObject("origin")
            val parent = View(activity)
            root.addView(parent, frame(origin, px(parentWidth.toDouble(), density), px(measure.getDouble("height"), density), density))
            val child = View(activity)
            child.setBackgroundColor(androidColor(visuals.getJSONObject("child").getString("color")))
            val childParams = FrameLayout.LayoutParams(
                if (childWidth.isNaN()) 0 else px(childWidth, density),
                px(visuals.getJSONObject("child").getDouble("height"), density),
            )
            childParams.leftMargin = px(origin.getDouble("x"), density)
            childParams.topMargin = px(origin.getDouble("y"), density)
            childParams.gravity = Gravity.TOP or Gravity.START
            root.addView(child, childParams)
            val witness = visuals.getJSONObject("witness")
            val witnessView = View(activity)
            witnessView.setBackgroundColor(androidColor(witness.getString("color")))
            root.addView(witnessView, frame(JSONObject().put("x", witness.getDouble("x")).put("y", witness.getDouble("y")), px(witness.getDouble("width"), density), px(witness.getDouble("height"), density), density))
            named["parent"] = parent
            named["child"] = child
            named["witness"] = witnessView
            meta.put("unit", unit).put("unitMapped", unit == "percent").put("reference", reference).put("resolvedDp", if (childWidth.isNaN()) JSONObject.NULL else childWidth)
        }
        "order-by-z" -> {
            val children = fields.array("children")
            val depth = fields.obj("depth")
            val stageBox = visuals.getJSONObject("stage")
            val stage = FrameLayout(activity)
            val views = linkedMapOf<String, View>()
            val groupBox = visuals.getJSONObject("group")
            val group = FrameLayout(activity)
            group.elevation = depth.getDouble("group").toFloat()
            val innerBox = visuals.getJSONObject("inner")
            val inner = View(activity)
            inner.setBackgroundColor(androidColor(innerBox.getString("color")))
            inner.elevation = depth.getDouble("inner").toFloat()
            group.addView(inner, FrameLayout.LayoutParams(px(innerBox.getDouble("width"), density), px(innerBox.getDouble("height"), density)))
            val outerBox = visuals.getJSONObject("outer")
            val outer = View(activity)
            outer.setBackgroundColor(androidColor(outerBox.getString("color")))
            outer.elevation = depth.getDouble("outer").toFloat()
            views["group"] = group
            views["outer"] = outer
            views["inner"] = inner
            for (index in 0 until children.length()) {
                when (val name = children.getString(index)) {
                    "group" -> stage.addView(group, frame(groupBox, px(groupBox.getDouble("width"), density), px(groupBox.getDouble("height"), density), density))
                    "outer" -> stage.addView(outer, frame(outerBox, px(outerBox.getDouble("width"), density), px(outerBox.getDouble("height"), density), density))
                }
            }
            root.addView(stage, frame(stageBox, px(stageBox.getDouble("width"), density), px(stageBox.getDouble("height"), density), density))
            named.putAll(views)
            meta.put("depth", depth).put("ordering", "View.elevation")
        }
        else -> meta.put("unsupportedOperation", operation)
    }
    val bitmap = render(root, px(width.toDouble(), density), px(height.toDouble(), density), afterLayout)
    val layout = JSONObject()
    named.forEach { (name, view) -> layout.put(name, rectJson(relativeTo(root, view))) }
    meta.put("layout", layout).put("clicks", clicks)
    if (operation == "button") {
        named["button"]?.let { button ->
            meta.put("measuredWidth", button.width).put("measuredHeight", button.height).put("displayed", (button as Button).text?.toString() ?: "")
        }
    }
    if (operation == "scroll-container") {
        val scroll = named["port"]
        meta.put("scrollY", (scroll as? ScrollView)?.scrollY ?: 0).put("scrollX", (scroll as? HorizontalScrollView)?.scrollX ?: 0)
    }
    return Drawn(bitmap, meta, root, named, fields.used.toList())
}

private fun addNodes(
    activity: ComponentActivity,
    parent: LinearLayout,
    children: JSONArray,
    visuals: JSONObject,
    named: MutableMap<String, View>,
    density: Float,
    spacing: Int,
    vertical: Boolean,
) {
    val nodes = visuals.getJSONObject("nodes")
    for (index in 0 until children.length()) {
        val name = children.getString(index)
        val spec = nodes.getJSONObject(name)
        val view = nodeView(activity, spec)
        val width = if (spec.has("width")) px(spec.getDouble("width"), density) else LinearLayout.LayoutParams.WRAP_CONTENT
        val height = if (spec.getString("kind") == "text") {
            if (spec.has("height")) px(spec.getDouble("height"), density) else LinearLayout.LayoutParams.WRAP_CONTENT
        } else {
            px(spec.getDouble("height"), density)
        }
        val params = LinearLayout.LayoutParams(width, height)
        if (index > 0) {
            if (vertical) params.topMargin = px(spacing.toDouble(), density) else params.marginStart = px(spacing.toDouble(), density)
        }
        parent.addView(view, params)
        named[name] = view
    }
}

private fun nodeView(activity: ComponentActivity, spec: JSONObject): View = when (spec.getString("kind")) {
    "swatch" -> View(activity).apply { setBackgroundColor(androidColor(spec.getString("color"))) }
    "text" -> TextView(activity).apply {
        text = spec.getString("text")
        setTextColor(androidColor(spec.getString("color")))
        textSize = spec.getDouble("sizeSp").toFloat()
    }
    else -> View(activity)
}

private fun swatch(activity: ComponentActivity, spec: JSONObject, density: Float): View {
    val view = View(activity)
    view.setBackgroundColor(androidColor(spec.getString("color")))
    view.layoutParams = LinearLayout.LayoutParams(px(spec.getDouble("width"), density), px(spec.getDouble("height"), density))
    return view
}

private fun spannableRuns(runs: JSONArray, visuals: JSONObject, density: Float): SpannableStringBuilder {
    val token = visuals.getString("inlineToken")
    val inline = visuals.getJSONObject("inline")
    val builder = SpannableStringBuilder()
    for (index in 0 until runs.length()) {
        val part = runs.getString(index)
        if (part == token) {
            val start = builder.length
            builder.append('\uFFFC')
            builder.setSpan(
                SwatchSpan(
                    px(inline.getDouble("width"), density),
                    px(inline.getDouble("height"), density),
                    androidColor(inline.getString("color")),
                ),
                start,
                builder.length,
                android.text.Spanned.SPAN_EXCLUSIVE_EXCLUSIVE,
            )
        } else {
            builder.append(part)
        }
    }
    return builder
}

private class SwatchSpan(private val boxWidth: Int, private val boxHeight: Int, private val color: Int) : ReplacementSpan() {
    override fun getSize(paint: Paint, text: CharSequence, start: Int, end: Int, fm: Paint.FontMetricsInt?): Int {
        fm?.let { metrics ->
            val font = paint.fontMetricsInt
            metrics.ascent = font.ascent
            metrics.descent = font.descent
            metrics.top = font.top
            metrics.bottom = font.bottom
        }
        return boxWidth
    }

    override fun draw(canvas: Canvas, text: CharSequence, start: Int, end: Int, x: Float, top: Int, y: Int, bottom: Int, paint: Paint) {
        val previous = paint.color
        paint.color = color
        val mid = (top + bottom) / 2f
        canvas.drawRect(x, mid - boxHeight / 2f, x + boxWidth, mid + boxHeight / 2f, paint)
        paint.color = previous
    }
}

private fun scaleType(fit: String) = when (fit) {
    "crop" -> ImageView.ScaleType.CENTER_CROP
    "fit" -> ImageView.ScaleType.FIT_CENTER
    "fill" -> ImageView.ScaleType.FIT_XY
    else -> ImageView.ScaleType.MATRIX
}

private fun applyDeclarations(view: View, declarations: JSONArray, visuals: JSONObject, density: Float) {
    val padding = px(visuals.getDouble("padding"), density)
    val color = androidColor(visuals.getString("background"))
    for (index in 0 until declarations.length()) {
        when (declarations.getString(index)) {
            "background" -> view.background = ColorDrawable(color)
            "padding" -> view.setPadding(padding, padding, padding, padding)
        }
    }
}

private fun resolveTheme(activity: ComponentActivity, attribute: String): Int {
    if (attribute != "android:colorBackground") return android.graphics.Color.TRANSPARENT
    val typed = TypedValue()
    val resolved = activity.theme.resolveAttribute(android.R.attr.colorBackground, typed, true)
    return if (resolved && typed.type in TypedValue.TYPE_FIRST_COLOR_INT..TypedValue.TYPE_LAST_COLOR_INT) typed.data else android.graphics.Color.TRANSPARENT
}

private fun inkFor(policy: String, role: String, inherited: String, themeColor: Int): Int = when (policy) {
    "provided" -> androidColor(inherited)
    "default" -> themeColor
    "provided-or-default" -> if (role == "provided") androidColor(inherited) else themeColor
    else -> themeColor
}

private fun frame(origin: JSONObject, width: Int, height: Int, density: Float): FrameLayout.LayoutParams {
    val params = FrameLayout.LayoutParams(width, height)
    params.leftMargin = px(origin.getDouble("x"), density)
    params.topMargin = px(origin.getDouble("y"), density)
    params.gravity = Gravity.TOP or Gravity.START
    return params
}
