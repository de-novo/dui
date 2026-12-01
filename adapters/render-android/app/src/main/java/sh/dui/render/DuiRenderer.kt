package sh.dui.render

import android.graphics.Typeface
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.drawIntoCanvas
import androidx.compose.ui.graphics.drawscope.withTransform
import androidx.compose.ui.graphics.nativeCanvas
import kotlin.math.max
import kotlin.math.min
import kotlin.math.roundToInt
import org.json.JSONObject

data class RenderEnvironment(
    val density: Float,
    val fontScale: Float,
    val interaction: String?,
    val colorScheme: String,
    val triggerActive: Boolean,
    val motionTimeMs: Float,
    val motionProgress: Float,
    val scrollOffset: Float,
)

data class LengthValue(val value: Float, val unit: String)
data class ClampValue(val min: LengthValue, val preferred: LengthValue, val max: LengthValue)

sealed interface StyleValue {
    data class LengthVal(val value: LengthValue) : StyleValue
    data class ClampVal(val value: ClampValue) : StyleValue
    data class ColorVal(val value: String) : StyleValue
    data class NumberVal(val value: Float) : StyleValue
    data class KeywordVal(val value: String) : StyleValue
    data class UnresolvedVal(val text: String, val reason: String, val refinement: StyleValue?) : StyleValue
    data class TracksVal(val tracks: List<GridTrack>) : StyleValue
    data class TransformsVal(val operations: List<TransformOperation>) : StyleValue
    data class TokenVal(val token: String, val resolved: StyleValue?) : StyleValue
}

data class GridTrack(
    val kind: String,
    val length: LengthValue? = null,
    val fr: Float? = null,
    val min: GridTrack? = null,
    val max: GridTrack? = null,
)

data class TransformOperation(
    val kind: String,
    val xLength: LengthValue? = null,
    val yLength: LengthValue? = null,
    val xNumber: Float? = null,
    val yNumber: Float? = null,
    val degrees: Float? = null,
)

data class StyleDeclaration(
    val property: String,
    val value: StyleValue,
    val whenCondition: JSONObject?,
)

data class DuiNode(
    val kind: String,
    val id: String,
    val tag: String? = null,
    val role: String? = null,
    val style: List<StyleDeclaration> = emptyList(),
    val children: List<DuiNode> = emptyList(),
    val text: String? = null,
    val placeholderReason: String? = null,
)

data class DuiComponent(val id: String, val name: String, val root: DuiNode)
data class DuiMotion(
    val id: String,
    val target: String,
    val property: String,
    val trigger: JSONObject,
    val from: StyleValue,
    val to: StyleValue,
    val durationMs: Float,
    val delayMs: Float,
    val easing: JSONObject,
)

data class DuiModel(
    val components: List<DuiComponent>,
    val tokens: Map<String, StyleValue>,
    val motion: List<DuiMotion>,
) {
    companion object {
        fun parse(json: JSONObject): DuiModel {
            val components = json.optJSONArray("components")?.let { array ->
                (0 until array.length()).map { index ->
                    val component = array.getJSONObject(index)
                    DuiComponent(
                        id = component.getString("id"),
                        name = component.optString("name"),
                        root = parseNode(component.getJSONObject("root")),
                    )
                }
            }.orEmpty()
            val tokens = mutableMapOf<String, StyleValue>()
            json.optJSONArray("tokens")?.let { array ->
                for (index in 0 until array.length()) {
                    val token = array.getJSONObject(index)
                    tokens[token.getString("id")] = parseStyleValue(token.getJSONObject("value"))
                }
            }
            val motion = json.optJSONArray("motion")?.let { array ->
                (0 until array.length()).map { index ->
                    val item = array.getJSONObject(index)
                    DuiMotion(
                        id = item.getString("id"),
                        target = item.getString("target"),
                        property = item.getString("property"),
                        trigger = item.getJSONObject("trigger"),
                        from = parseStyleValue(item.getJSONObject("from")),
                        to = parseStyleValue(item.getJSONObject("to")),
                        durationMs = item.optDouble("durationMs", 0.0).toFloat(),
                        delayMs = item.optDouble("delayMs", 0.0).toFloat(),
                        easing = item.getJSONObject("easing"),
                    )
                }
            }.orEmpty()
            return DuiModel(components, tokens, motion)
        }

        private fun parseNode(json: JSONObject): DuiNode {
            val style = json.optJSONArray("style")?.let { array ->
                (0 until array.length()).map { index ->
                    val declaration = array.getJSONObject(index)
                    StyleDeclaration(
                        property = declaration.getString("property"),
                        value = parseStyleValue(declaration.getJSONObject("value")),
                        whenCondition = declaration.optJSONObject("when"),
                    )
                }
            }.orEmpty()
            val children = json.optJSONArray("children")?.let { array ->
                (0 until array.length()).map { index -> parseNode(array.getJSONObject(index)) }
            }.orEmpty()
            val text = if (json.optString("kind") == "text") {
                json.optJSONArray("parts")?.let { parts ->
                    buildString {
                        for (index in 0 until parts.length()) {
                            val part = parts.getJSONObject(index)
                            if (part.optString("kind") == "literal") append(part.optString("value"))
                        }
                    }
                }
            } else null
            return DuiNode(
                kind = json.getString("kind"),
                id = json.getString("id"),
                tag = json.optString("tag").ifEmpty { null },
                role = json.optString("role").ifEmpty { null },
                style = style,
                children = children,
                text = text,
                placeholderReason = json.optString("reason").ifEmpty { null },
            )
        }

        private fun parseLength(json: JSONObject) = LengthValue(
            json.getDouble("value").toFloat(),
            json.getString("unit"),
        )

        private fun parseTrack(value: Any): GridTrack = when (value) {
            is String -> GridTrack(value)
            is JSONObject -> when {
                value.has("fr") -> GridTrack("fr", fr = value.getDouble("fr").toFloat())
                value.has("min") && value.has("max") -> GridTrack(
                    "minmax",
                    min = parseTrack(value.get("min")),
                    max = parseTrack(value.get("max")),
                )
                value.has("value") && value.has("unit") -> GridTrack("length", length = parseLength(value))
                else -> GridTrack("auto")
            }
            else -> GridTrack("auto")
        }

        private fun parseStyleValue(json: JSONObject): StyleValue = when (json.getString("kind")) {
            "length" -> StyleValue.LengthVal(parseLength(json))
            "clamp" -> StyleValue.ClampVal(
                ClampValue(
                    parseLength(json.getJSONObject("min")),
                    parseLength(json.getJSONObject("preferred")),
                    parseLength(json.getJSONObject("max")),
                ),
            )
            "color" -> StyleValue.ColorVal(json.getString("value"))
            "number" -> StyleValue.NumberVal(json.getDouble("value").toFloat())
            "keyword" -> StyleValue.KeywordVal(json.getString("value"))
            "unresolved" -> StyleValue.UnresolvedVal(
                json.getString("text"),
                json.getString("reason"),
                json.optJSONObject("refinement")?.let { parseStyleValue(it) },
            )
            "tracks" -> StyleValue.TracksVal(
                json.getJSONArray("tracks").let { array ->
                    (0 until array.length()).map { index -> parseTrack(array.get(index)) }
                },
            )
            "transforms" -> StyleValue.TransformsVal(
                json.getJSONArray("operations").let { array ->
                    (0 until array.length()).map { index ->
                        val operation = array.getJSONObject(index)
                        when {
                            operation.has("translate") -> {
                                val translate = operation.getJSONObject("translate")
                                TransformOperation(
                                    "translate",
                                    xLength = parseLength(translate.getJSONObject("x")),
                                    yLength = parseLength(translate.getJSONObject("y")),
                                )
                            }
                            operation.has("scale") -> {
                                val scale = operation.getJSONObject("scale")
                                TransformOperation(
                                    "scale",
                                    xNumber = scale.getDouble("x").toFloat(),
                                    yNumber = scale.getDouble("y").toFloat(),
                                )
                            }
                            else -> TransformOperation(
                                "rotate",
                                degrees = operation.getJSONObject("rotate").getDouble("degrees").toFloat(),
                            )
                        }
                    }
                },
            )
            "token" -> StyleValue.TokenVal(
                json.getString("token"),
                json.optJSONObject("resolved")?.let { parseStyleValue(it) },
            )
            else -> error("unknown style value kind ${json.getString("kind")}")
        }
    }
}

data class ComputedStyle(
    val values: Map<String, StyleValue>,
    val unresolved: List<Pair<String, StyleValue.UnresolvedVal>>,
)

data class FrameNode(
    val node: DuiNode,
    val style: ComputedStyle,
    var x: Float,
    var y: Float,
    var width: Float,
    var height: Float,
    val children: MutableList<FrameNode> = mutableListOf(),
    var text: String? = null,
    val borderLeftWidth: Float = 0f,
    val borderRightWidth: Float = 0f,
    val borderTopWidth: Float = 0f,
    val borderBottomWidth: Float = 0f,
)

class DuiLayoutEngine(
    private val model: DuiModel,
    private val environment: RenderEnvironment,
    private val viewportWidth: Float,
    private val viewportHeight: Float,
) {
    fun layout(root: DuiNode): FrameNode {
        return layoutNode(root, 0f, 0f, viewportWidth, viewportHeight, emptyComputed(), 0f, 0f)
            ?: FrameNode(root, emptyComputed(), 0f, 0f, viewportWidth, viewportHeight)
    }

    private fun emptyComputed() = ComputedStyle(emptyMap(), emptyList())

    private fun conditionMatches(condition: JSONObject?): Boolean {
        if (condition == null) return true
        condition.optJSONObject("minWidth")?.let {
            if (resolveLength(parseLengthValue(it), viewportWidth, 16f) > viewportWidth + 0.01f) return false
        }
        condition.optJSONObject("maxWidth")?.let {
            if (resolveLength(parseLengthValue(it), viewportWidth, 16f) < viewportWidth - 0.01f) return false
        }
        condition.optString("interaction").takeIf { it.isNotEmpty() }?.let {
            if (environment.interaction != it) return false
        }
        condition.optString("colorScheme").takeIf { it.isNotEmpty() }?.let {
            if (environment.colorScheme != it) return false
        }
        condition.optJSONObject("expr")?.let { expr ->
            val actual = evaluateExpression(expr)
            val expected = if (condition.has("equals")) condition.get("equals") else true
            if (!jsonEquals(actual, expected)) return false
        }
        return true
    }

    private fun evaluateExpression(expr: JSONObject): Any? = when (expr.optString("kind")) {
        "literal" -> expr.opt("value")
        "undefined" -> null
        "unary" -> if (expr.optString("operator") == "!") !(truthy(evaluateExpression(expr.getJSONObject("value")))) else null
        "binary" -> {
            val left = evaluateExpression(expr.getJSONObject("left"))
            val right = evaluateExpression(expr.getJSONObject("right"))
            when (expr.optString("operator")) {
                "===" -> jsonEquals(left, right)
                "!==" -> !jsonEquals(left, right)
                "&&" -> truthy(left) && truthy(right)
                "||" -> truthy(left) || truthy(right)
                else -> null
            }
        }
        else -> null
    }

    private fun truthy(value: Any?): Boolean = when (value) {
        null -> false
        is Boolean -> value
        is Number -> value.toDouble() != 0.0
        is String -> value.isNotEmpty()
        else -> true
    }

    private fun jsonEquals(left: Any?, right: Any?): Boolean {
        if (left is Number && right is Number) return left.toDouble() == right.toDouble()
        return left == right
    }

    private fun parseLengthValue(json: JSONObject) = LengthValue(
        json.getDouble("value").toFloat(),
        json.getString("unit"),
    )

    fun computedStyle(node: DuiNode, parent: ComputedStyle): ComputedStyle {
        val values = mutableMapOf<String, StyleValue>()
        val unresolved = mutableListOf<Pair<String, StyleValue.UnresolvedVal>>()
        for ((property, value) in inheritableValues(parent.values)) values[property] = value
        for (declaration in node.style) {
            if (!conditionMatches(declaration.whenCondition)) continue
            var value = declaration.value
            if (value is StyleValue.TokenVal) {
                value = value.resolved ?: model.tokens[value.token] ?: continue
            }
            if (value is StyleValue.UnresolvedVal) {
                unresolved.add(declaration.property to value)
                value.refinement?.let { values[declaration.property] = it }
                continue
            }
            if (value is StyleValue.KeywordVal && value.value == "inherit") {
                parent.values[declaration.property]?.let { values[declaration.property] = it }
                continue
            }
            values[declaration.property] = value
        }
        val motion = model.motion.filter { it.target == node.id }
        for (item in motion) {
            motionValue(item)?.let { values[item.property] = it }
        }
        return ComputedStyle(values, unresolved)
    }

    private fun inheritableValues(values: Map<String, StyleValue>): Map<String, StyleValue> {
        val inheritable = setOf(
            "color", "fontFamily", "fontSize", "fontWeight", "fontStyle", "lineHeight",
            "letterSpacing", "textAlign", "textDecorationLine", "textTransform", "whiteSpace",
            "writingDirection", "fontOpticalSize", "lineSpacing",
        )
        return values.filterKeys { it in inheritable }
    }

    private fun motionValue(motion: DuiMotion): StyleValue? {
        val triggerKind = motion.trigger.optString("kind")
        val active = when (triggerKind) {
            "state", "presence" -> environment.triggerActive
            "gesture", "scroll" -> true
            else -> false
        }
        if (!active) return motion.from
        val raw = when (triggerKind) {
            "gesture", "scroll" -> environment.motionProgress
            else -> {
                if (motion.durationMs <= 0f) 1f else (environment.motionTimeMs - motion.delayMs) / motion.durationMs
            }
        }.coerceIn(0f, 1f)
        val progress = easingProgress(motion.easing, raw)
        return interpolateStyle(motion.from, motion.to, progress)
    }

    private fun easingProgress(easing: JSONObject, x: Float): Float {
        return when (easing.optString("kind")) {
            "linear" -> x
            "ease" -> cubicBezier(0.25f, 0.1f, 0.25f, 1f, x)
            "ease-in" -> cubicBezier(0.42f, 0f, 1f, 1f, x)
            "ease-out" -> cubicBezier(0f, 0f, 0.58f, 1f, x)
            "ease-in-out" -> cubicBezier(0.42f, 0f, 0.58f, 1f, x)
            "cubicBezier" -> {
                val points = easing.optJSONArray("points")
                if (points == null || points.length() != 4) x else cubicBezier(
                    points.getDouble(0).toFloat(), points.getDouble(1).toFloat(),
                    points.getDouble(2).toFloat(), points.getDouble(3).toFloat(), x,
                )
            }
            else -> x
        }.coerceIn(0f, 1f)
    }

    private fun cubicBezier(x1: Float, y1: Float, x2: Float, y2: Float, x: Float): Float {
        var low = 0f
        var high = 1f
        var t = x
        repeat(24) {
            t = (low + high) / 2f
            val cx = bezier(t, 0f, x1, x2, 1f)
            if (cx < x) low = t else high = t
        }
        return bezier(t, 0f, y1, y2, 1f)
    }

    private fun bezier(t: Float, p0: Float, p1: Float, p2: Float, p3: Float): Float {
        val u = 1f - t
        return u * u * u * p0 + 3f * u * u * t * p1 + 3f * u * t * t * p2 + t * t * t * p3
    }

    private fun interpolateStyle(from: StyleValue, to: StyleValue, progress: Float): StyleValue? {
        if (from is StyleValue.NumberVal && to is StyleValue.NumberVal) {
            return StyleValue.NumberVal(from.value + (to.value - from.value) * progress)
        }
        if (from is StyleValue.ColorVal && to is StyleValue.ColorVal) {
            val a = parseColorComponents(from.value)
            val b = parseColorComponents(to.value)
            if (a != null && b != null) {
                val mixed = IntArray(4) { index -> (a[index] + (b[index] - a[index]) * progress).roundToInt().coerceIn(0, 255) }
                return StyleValue.ColorVal("#%02x%02x%02x%02x".format(mixed[0], mixed[1], mixed[2], mixed[3]))
            }
        }
        if (from is StyleValue.LengthVal && to is StyleValue.LengthVal && from.value.unit == to.value.unit) {
            return StyleValue.LengthVal(LengthValue(from.value.value + (to.value.value - from.value.value) * progress, from.value.unit))
        }
        return if (progress >= 1f) to else from
    }

    private fun layoutNode(
        node: DuiNode,
        x: Float,
        y: Float,
        availableWidth: Float,
        availableHeight: Float,
        parentStyle: ComputedStyle,
        containingX: Float,
        containingY: Float,
    ): FrameNode? {
        if (node.kind != "element" && node.kind != "layer" && node.kind != "text") return null
        val style = computedStyle(node, parentStyle)
        if (keyword(style, "display") == "none") return null
        val fontSize = dimension(style, "fontSize", availableWidth, availableHeight) ?: 16f * environment.density
        val horizontal = writingDirection(style) == "rtl"
        val marginStart = dimension(style, "marginStart", availableWidth, availableHeight) ?: 0f
        val marginEnd = dimension(style, "marginEnd", availableWidth, availableHeight) ?: 0f
        val marginLeft = if (horizontal) marginEnd else marginStart
        val marginRight = if (horizontal) marginStart else marginEnd
        val marginTop = dimension(style, "marginTop", availableWidth, availableHeight) ?: 0f
        val borderLeft = dimension(style, "borderLeftWidth", availableWidth, availableHeight)
            ?: dimension(style, "borderWidth", availableWidth, availableHeight) ?: 0f
        val borderRight = dimension(style, "borderRightWidth", availableWidth, availableHeight)
            ?: dimension(style, "borderWidth", availableWidth, availableHeight) ?: 0f
        val borderTop = dimension(style, "borderTopWidth", availableWidth, availableHeight)
            ?: dimension(style, "borderWidth", availableWidth, availableHeight) ?: 0f
        val borderBottom = dimension(style, "borderBottomWidth", availableWidth, availableHeight)
            ?: dimension(style, "borderWidth", availableWidth, availableHeight) ?: 0f
        val paddingStart = dimension(style, "paddingStart", availableWidth, availableHeight) ?: 0f
        val paddingEnd = dimension(style, "paddingEnd", availableWidth, availableHeight) ?: 0f
        val paddingLeft = if (horizontal) paddingEnd else paddingStart
        val paddingRight = if (horizontal) paddingStart else paddingEnd
        val paddingTop = dimension(style, "paddingTop", availableWidth, availableHeight) ?: 0f
        val paddingBottom = dimension(style, "paddingBottom", availableWidth, availableHeight) ?: 0f
        val horizontalExtras = paddingLeft + paddingRight + borderLeft + borderRight
        val verticalExtras = paddingTop + paddingBottom + borderTop + borderBottom

        val borderBox = keyword(style, "boxSizing") == "border-box"
        val widthValue = dimension(style, "width", availableWidth, availableHeight)
        val heightValue = dimension(style, "height", availableWidth, availableHeight)
        val isText = node.kind == "text"
        val widthKeyword = keyword(style, "width")
        val heightKeyword = keyword(style, "height")
        val fitContentWidth = widthKeyword == "fit"
        var outerWidth = widthValue?.let { if (borderBox) it else it + horizontalExtras }
            ?: if (isText) measureText(node.text.orEmpty(), style, fontSize).first else availableWidth - marginLeft - marginRight
        outerWidth = applyMinMax(outerWidth, style, "Width", availableWidth, availableHeight)
        val contentX = x + marginLeft + borderLeft + paddingLeft
        val contentY = y + marginTop + borderTop + paddingTop
        val contentWidth = (outerWidth - horizontalExtras).coerceAtLeast(0f)
        val contentHeightAvailable = (availableHeight - verticalExtras).coerceAtLeast(0f)

        val initialOuterHeight = heightValue?.let { if (borderBox) it else it + verticalExtras }
            ?: if (heightKeyword == "fill") (availableHeight - marginTop) else 0f
        val frame = FrameNode(
            node = node,
            style = style,
            x = x + marginLeft,
            y = y + marginTop,
            width = outerWidth,
            height = initialOuterHeight,
            text = if (isText) transformText(node.text.orEmpty(), style) else null,
            borderLeftWidth = borderLeft,
            borderRightWidth = borderRight,
            borderTopWidth = borderTop,
            borderBottomWidth = borderBottom,
        )

        if (isText) {
            val measured = measureText(frame.text.orEmpty(), style, fontSize, contentWidth)
            if (widthValue == null) frame.width = measured.first + horizontalExtras
            if (heightValue == null) frame.height = measured.second + verticalExtras
        } else {
            val explicitContentHeight = heightValue?.let {
                (if (borderBox) it else it + verticalExtras) - verticalExtras
            }
            layoutChildren(frame, node, contentX, contentY, contentWidth, explicitContentHeight ?: contentHeightAvailable, style)
            if (fitContentWidth) {
                val right = frame.children.maxOfOrNull { child -> child.x + child.width } ?: contentX
                frame.width = (right - contentX + paddingRight + borderRight).coerceAtLeast(0f)
            }
            if (heightValue == null && heightKeyword != "fill") {
                val bottom = frame.children.maxOfOrNull { child -> child.y + child.height } ?: contentY
                frame.height = bottom - contentY + paddingBottom + borderBottom
            }
        }
        frame.height = applyMinMax(frame.height, style, "Height", availableWidth, availableHeight)

        when (keyword(style, "position")) {
            "relative", "sticky" -> {
                frame.x += (dimension(style, "left", availableWidth, availableHeight) ?: 0f) -
                    (dimension(style, "right", availableWidth, availableHeight) ?: 0f)
                frame.y += (dimension(style, "top", availableWidth, availableHeight) ?: 0f) -
                    (dimension(style, "bottom", availableWidth, availableHeight) ?: 0f)
                if (keyword(style, "position") == "sticky") frame.y += environment.scrollOffset
            }
            "absolute", "fixed" -> {
                val baseX = if (keyword(style, "position") == "fixed") 0f else containingX
                val baseY = if (keyword(style, "position") == "fixed") 0f else containingY
                dimension(style, "left", availableWidth, availableHeight)?.let { frame.x = baseX + it }
                dimension(style, "right", availableWidth, availableHeight)?.let { frame.x = baseX + availableWidth - frame.width - it }
                dimension(style, "top", availableWidth, availableHeight)?.let { frame.y = baseY + it }
                dimension(style, "bottom", availableWidth, availableHeight)?.let { frame.y = baseY + availableHeight - frame.height - it }
            }
        }
        return frame
    }

    private fun layoutChildren(
        frame: FrameNode,
        node: DuiNode,
        contentX: Float,
        contentY: Float,
        contentWidth: Float,
        contentHeight: Float,
        style: ComputedStyle,
    ) {
        val display = keyword(style, "display") ?: "block"
        val direction = keyword(style, "direction") ?: "column"
        when {
            display == "grid" || display == "inline-grid" -> layoutGrid(frame, node, contentX, contentY, contentWidth, contentHeight, style)
            direction == "overlay" -> layoutOverlay(frame, node, contentX, contentY, contentWidth, contentHeight, style)
            display == "flex" || display == "inline-flex" || direction == "row" || direction == "column" ->
                layoutFlex(frame, node, contentX, contentY, contentWidth, contentHeight, style, direction)
            display == "table" || display == "table-row" -> layoutTable(frame, node, contentX, contentY, contentWidth, contentHeight, style)
            else -> layoutBlock(frame, node, contentX, contentY, contentWidth, contentHeight, style)
        }
    }

    private fun layoutBlock(frame: FrameNode, node: DuiNode, x: Float, y: Float, width: Float, height: Float, style: ComputedStyle) {
        var cursor = y
        val gap = dimension(style, "rowGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
        for ((index, child) in node.children.withIndex()) {
            val childFrame = layoutNode(child, x, cursor, width, height, style, x, y) ?: continue
            frame.children.add(childFrame)
            cursor = max(cursor, childFrame.y + childFrame.height + gap)
            if (index == node.children.lastIndex) cursor -= gap
        }
    }

    private fun layoutOverlay(frame: FrameNode, node: DuiNode, x: Float, y: Float, width: Float, height: Float, style: ComputedStyle) {
        for (child in node.children) {
            layoutNode(child, x, y, width, height, style, x, y)?.let(frame.children::add)
        }
    }

    private fun layoutFlex(frame: FrameNode, node: DuiNode, x: Float, y: Float, width: Float, height: Float, style: ComputedStyle, direction: String) {
        val row = direction == "row"
        val mainAvailable = if (row) width else height
        val crossAvailable = if (row) height else width
        val gap = if (row) {
            dimension(style, "columnGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
        } else {
            dimension(style, "rowGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
        }
        data class Item(val node: DuiNode, val frame: FrameNode, val order: Int, val index: Int)
        val items = node.children.mapIndexedNotNull { index, child ->
            val childFrame = layoutNode(child, x, y, width, height, style, x, y) ?: return@mapIndexedNotNull null
            val order = numberValue(childFrame.style, "order")?.toInt() ?: 0
            Item(child, childFrame, order, index)
        }.sortedWith(compareBy<Item> { it.order }.thenBy { it.index })
        if (items.isEmpty()) return
        val fixedMain = items.sumOf { item -> (if (row) item.frame.width else item.frame.height).toDouble() }.toFloat() +
            gap * (items.size - 1).coerceAtLeast(0)
        val growTotal = items.sumOf { item -> (numberValue(item.frame.style, "grow") ?: 0f).toDouble() }.toFloat()
        val extra = (mainAvailable - fixedMain).coerceAtLeast(0f)
        if (growTotal > 0f && extra > 0f) {
            for (item in items) {
                val grow = numberValue(item.frame.style, "grow") ?: 0f
                val addition = extra * grow / growTotal
                if (row) item.frame.width += addition else item.frame.height += addition
            }
        }
        if (row && keyword(style, "wrap") == "wrap") {
            val rowGap = dimension(style, "rowGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
            val lines = mutableListOf<MutableList<Item>>()
            var currentLine = mutableListOf<Item>()
            var currentMain = 0f
            for (item in items) {
                val itemMain = item.frame.width
                val needed = if (currentLine.isEmpty()) itemMain else currentMain + gap + itemMain
                if (currentLine.isNotEmpty() && needed > mainAvailable + 0.01f) {
                    lines.add(currentLine)
                    currentLine = mutableListOf()
                    currentMain = 0f
                }
                currentLine.add(item)
                currentMain = if (currentLine.size == 1) itemMain else currentMain + gap + itemMain
            }
            if (currentLine.isNotEmpty()) lines.add(currentLine)
            val justify = keyword(style, "justifyContent") ?: "start"
            val align = keyword(style, "alignItems") ?: "start"
            var crossCursor = 0f
            for (line in lines) {
                val lineMain = line.sumOf { it.frame.width.toDouble() }.toFloat() + gap * (line.size - 1).coerceAtLeast(0)
                val lineCross = line.maxOf { it.frame.height }
                val remaining = (mainAvailable - lineMain).coerceAtLeast(0f)
                var cursor = when (justify) {
                    "center" -> remaining / 2f
                    "end" -> remaining
                    else -> 0f
                }
                for ((index, item) in line.withIndex()) {
                    if (index > 0) cursor += gap
                    val crossSize = item.frame.height
                    val crossPosition = when (align) {
                        "center" -> (lineCross - crossSize) / 2f
                        "end" -> lineCross - crossSize
                        else -> 0f
                    }
                    item.frame.x = x + cursor
                    item.frame.y = y + crossCursor + crossPosition
                    cursor += item.frame.width
                    frame.children.add(item.frame)
                }
                crossCursor += lineCross + rowGap
            }
            return
        }
        val usedMain = items.sumOf { item -> (if (row) item.frame.width else item.frame.height).toDouble() }.toFloat() +
            gap * (items.size - 1).coerceAtLeast(0)
        val remaining = (mainAvailable - usedMain).coerceAtLeast(0f)
        val justify = keyword(style, "justifyContent") ?: "start"
        var cursor = when (justify) {
            "center" -> remaining / 2f
            "end" -> remaining
            else -> 0f
        }
        val gaps = items.indices.map { index ->
            when (justify) {
                "spaceBetween" -> if (items.size > 1 && index > 0) remaining / (items.size - 1) else 0f
                "spaceAround" -> if (items.isNotEmpty()) remaining / items.size else 0f
                "spaceEvenly" -> if (items.isNotEmpty()) remaining / (items.size + 1) else 0f
                else -> if (index > 0) gap else 0f
            }
        }
        if (justify == "spaceAround") cursor += gaps.firstOrNull()?.div(2f) ?: 0f
        if (justify == "spaceEvenly") cursor += gaps.firstOrNull() ?: 0f
        for ((index, item) in items.withIndex()) {
            if (index > 0 && justify != "spaceAround" && justify != "spaceEvenly") cursor += gaps[index]
            val mainSize = if (row) item.frame.width else item.frame.height
            val crossSize = if (row) item.frame.height else item.frame.width
            val align = keyword(style, "alignItems") ?: "start"
            var crossPosition = when (align) {
                "center" -> (crossAvailable - crossSize) / 2f
                "end" -> crossAvailable - crossSize
                else -> 0f
            }
            if (align == "stretch" && crossSize < crossAvailable) {
                if (row) item.frame.height = crossAvailable else item.frame.width = crossAvailable
                crossPosition = 0f
            }
            if (row) {
                item.frame.x = x + cursor
                item.frame.y = y + crossPosition
            } else {
                item.frame.x = x + crossPosition
                item.frame.y = y + cursor
            }
            if (justify == "spaceAround" || justify == "spaceEvenly") cursor += mainSize + gaps.getOrElse(index + 1) { 0f }
            else cursor += mainSize
            frame.children.add(item.frame)
        }
    }

    private fun trackSize(track: GridTrack, available: Float, fontSize: Float): Float = when (track.kind) {
        "length" -> track.length?.let { resolveLength(it, available, fontSize) } ?: 0f
        "fr" -> available * (track.fr ?: 1f) / max(1f, track.fr ?: 1f)
        "min-content" -> 32f * environment.density
        "max-content" -> 64f * environment.density
        "auto" -> 48f * environment.density
        "minmax" -> {
            val minSize = track.min?.let { trackSize(it, available, fontSize) } ?: 0f
            val maxSize = track.max?.let { trackSize(it, available, fontSize) } ?: minSize
            max(minSize, maxSize)
        }
        else -> 0f
    }

    private fun layoutGrid(frame: FrameNode, node: DuiNode, x: Float, y: Float, width: Float, height: Float, style: ComputedStyle) {
        val columns = (style.values["gridTemplateColumns"] as? StyleValue.TracksVal)?.tracks.orEmpty()
        val rows = (style.values["gridTemplateRows"] as? StyleValue.TracksVal)?.tracks.orEmpty()
        val columnCount = max(1, columns.size)
        val fontSize = dimension(style, "fontSize", width, height) ?: 16f * environment.density
        val rawColumnSizes = columns.map { trackSize(it, width, fontSize) }.toMutableList()
        val rawRowSizes = rows.map { trackSize(it, height, fontSize) }.toMutableList()
        distributeFractionTracks(columns, rawColumnSizes, width)
        distributeFractionTracks(rows, rawRowSizes, height)
        while (rawColumnSizes.size < columnCount) rawColumnSizes.add(width / columnCount)
        val columnGap = dimension(style, "columnGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
        val rowGap = dimension(style, "rowGap", width, height) ?: dimension(style, "gap", width, height) ?: 0f
        node.children.forEachIndexed { index, child ->
            val provisional = layoutNode(child, x, y, width, height, style, x, y) ?: return@forEachIndexed
            val columnStart = (numberValue(provisional.style, "gridColumnStart")?.toInt() ?: (index % columnCount) + 1).coerceAtLeast(1)
            val rowStart = (numberValue(provisional.style, "gridRowStart")?.toInt() ?: index / columnCount + 1).coerceAtLeast(1)
            val columnSpan = (numberValue(provisional.style, "gridColumnSpan")?.toInt() ?: 1).coerceAtLeast(1)
            val rowSpan = (numberValue(provisional.style, "gridRowSpan")?.toInt() ?: 1).coerceAtLeast(1)
            while (rawRowSizes.size < rowStart + rowSpan - 1) rawRowSizes.add(48f * environment.density)
            val cellX = x + rawColumnSizes.take(columnStart - 1).sum().toFloat() + columnGap * (columnStart - 1)
            val cellY = y + rawRowSizes.take(rowStart - 1).sum().toFloat() + rowGap * (rowStart - 1)
            val cellWidth = rawColumnSizes.subList(columnStart - 1, min(rawColumnSizes.size, columnStart - 1 + columnSpan)).sum().toFloat() +
                columnGap * (columnSpan - 1)
            val cellHeight = rawRowSizes.subList(rowStart - 1, min(rawRowSizes.size, rowStart - 1 + rowSpan)).sum().toFloat() +
                rowGap * (rowSpan - 1)
            provisional.x = cellX
            provisional.y = cellY
            if (provisional.width <= 0f) provisional.width = cellWidth
            if (provisional.height <= 0f) provisional.height = cellHeight
            frame.children.add(provisional)
        }
    }

    private fun distributeFractionTracks(tracks: List<GridTrack>, sizes: MutableList<Float>, available: Float) {
        val fractionTotal = tracks.sumOf { if (it.kind == "fr") (it.fr ?: 1f).toDouble() else 0.0 }.toFloat()
        if (fractionTotal <= 0f) return
        val fixed = tracks.zip(sizes).sumOf { (track, size) -> if (track.kind == "fr") 0.0 else size.toDouble() }.toFloat()
        val remaining = (available - fixed).coerceAtLeast(0f)
        tracks.forEachIndexed { index, track ->
            if (track.kind == "fr") sizes[index] = remaining * (track.fr ?: 1f) / fractionTotal
        }
    }

    private fun layoutTable(frame: FrameNode, node: DuiNode, x: Float, y: Float, width: Float, height: Float, style: ComputedStyle) {
        var cursor = y
        val rows = if (node.children.any { keyword(computedStyle(it, style), "display") == "table-row" }) node.children else listOf(node)
        val columnCount = rows.maxOfOrNull { row -> if (row === node) node.children.size else row.children.size }?.coerceAtLeast(1) ?: 1
        val columnWidth = width / columnCount
        for (row in rows) {
            val cells = if (row === node) node.children else row.children
            var rowHeight = 0f
            val frames = mutableListOf<FrameNode>()
            cells.forEachIndexed { column, cell ->
                layoutNode(cell, x + column * columnWidth, cursor, columnWidth, height, style, x, cursor)?.let {
                    frames.add(it)
                    rowHeight = max(rowHeight, it.height)
                }
            }
            for ((column, cellFrame) in frames.withIndex()) {
                cellFrame.x = x + column * columnWidth
                cellFrame.y = cursor
                if (keyword(style, "verticalAlign") == "middle") cellFrame.y += (rowHeight - cellFrame.height) / 2f
                if (keyword(style, "verticalAlign") == "bottom") cellFrame.y += rowHeight - cellFrame.height
                frame.children.add(cellFrame)
            }
            cursor += rowHeight
        }
    }

    private fun measureText(text: String, style: ComputedStyle, fontSize: Float, maxWidth: Float = Float.MAX_VALUE): Pair<Float, Float> {
        val paint = textPaint(style, fontSize)
        val whiteSpace = keyword(style, "whiteSpace") ?: "normal"
        val preserve = whiteSpace.startsWith("pre")
        val sourceLines = if (preserve) text.split('\n') else listOf(text.replace(Regex("\\s+"), " ").trim())
        val lines = mutableListOf<String>()
        for (sourceLine in sourceLines) {
            if (whiteSpace == "nowrap" || maxWidth == Float.MAX_VALUE || paint.measureText(sourceLine) <= maxWidth) {
                lines.add(sourceLine)
            } else {
                var current = ""
                for (word in sourceLine.split(' ')) {
                    val candidate = if (current.isEmpty()) word else "$current $word"
                    if (current.isNotEmpty() && paint.measureText(candidate) > maxWidth) {
                        lines.add(current)
                        current = word
                    } else current = candidate
                }
                if (current.isNotEmpty()) lines.add(current)
            }
        }
        val lineHeight = dimension(style, "lineHeight", maxWidth, viewportHeight) ?: fontSize * 1.2f
        val extra = dimension(style, "lineSpacing", maxWidth, viewportHeight) ?: 0f
        val width = lines.maxOfOrNull { paint.measureText(it) } ?: 0f
        return width to (lines.size.coerceAtLeast(1) * lineHeight + (lines.size - 1).coerceAtLeast(0) * extra)
    }

    private fun textPaint(style: ComputedStyle, fontSize: Float): android.graphics.Paint {
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        paint.textSize = fontSize
        val family = (style.values["fontFamily"] as? StyleValue.KeywordVal)?.value.orEmpty()
        val weight = (numberValue(style, "fontWeight") ?: 400f).roundToInt()
        val italic = keyword(style, "fontStyle") == "italic"
        val base = when {
            family.contains("mono", ignoreCase = true) -> Typeface.MONOSPACE
            family.contains("serif", ignoreCase = true) -> Typeface.SERIF
            else -> Typeface.DEFAULT
        }
        paint.typeface = Typeface.create(base, if (weight >= 600) Typeface.BOLD else Typeface.NORMAL)
        if (italic) paint.textSkewX = -0.25f
        (dimension(style, "letterSpacing", viewportWidth, viewportHeight))?.let { paint.letterSpacing = it / fontSize }
        keyword(style, "textDecorationLine")?.let {
            if (it == "underline") paint.isUnderlineText = true
            if (it == "line-through") paint.isStrikeThruText = true
        }
        return paint
    }

    private fun transformText(text: String, style: ComputedStyle): String = when (keyword(style, "textTransform")) {
        "uppercase" -> text.uppercase()
        "lowercase" -> text.lowercase()
        "capitalize" -> text.split(' ').joinToString(" ") { word -> word.replaceFirstChar { it.uppercase() } }
        else -> text
    }

    private fun applyMinMax(size: Float, style: ComputedStyle, axis: String, width: Float, height: Float): Float {
        val base = if (axis == "Width") width else height
        val minValue = dimension(style, "min$axis", base, height)
        val maxValue = dimension(style, "max$axis", base, height)
        var result = size
        if (minValue != null) result = max(result, minValue)
        if (maxValue != null) result = min(result, maxValue)
        return result
    }

    private fun writingDirection(style: ComputedStyle): String = keyword(style, "writingDirection") ?: "ltr"

    private fun keyword(style: ComputedStyle, property: String): String? =
        (style.values[property] as? StyleValue.KeywordVal)?.value

    private fun numberValue(style: ComputedStyle, property: String): Float? =
        (style.values[property] as? StyleValue.NumberVal)?.value

    private fun dimension(style: ComputedStyle, property: String, horizontalBase: Float, verticalBase: Float): Float? {
        val fontSize = (style.values["fontSize"] as? StyleValue.LengthVal)?.let {
            resolveLength(it.value, horizontalBase, 16f * environment.density)
        } ?: 16f * environment.density
        val base = if (property.contains("height", ignoreCase = true) || property.startsWith("top") || property.startsWith("bottom")) verticalBase else horizontalBase
        return when (val value = style.values[property]) {
            is StyleValue.LengthVal -> resolveLength(value.value, base, fontSize)
            is StyleValue.ClampVal -> {
                val min = resolveLength(value.value.min, base, fontSize)
                val preferred = resolveLength(value.value.preferred, base, fontSize)
                val max = resolveLength(value.value.max, base, fontSize)
                preferred.coerceIn(min, max)
            }
            else -> null
        }
    }

    private fun resolveLength(length: LengthValue, percentBase: Float, fontSize: Float): Float {
        val density = environment.density
        return when (length.unit) {
            "px", "dp" -> length.value * density
            "sp" -> length.value * density * environment.fontScale
            "pt" -> length.value * 96f / 72f * density
            "rem" -> length.value * 16f * density
            "em" -> length.value * fontSize
            "percent" -> percentBase * length.value / 100f
            "vw", "svw", "lvw", "dvw" -> viewportWidth * length.value / 100f
            "vh", "svh", "lvh", "dvh" -> viewportHeight * length.value / 100f
            "vmin" -> min(viewportWidth, viewportHeight) * length.value / 100f
            "vmax" -> max(viewportWidth, viewportHeight) * length.value / 100f
            else -> length.value * density
        }
    }
}

private fun parseColorComponents(value: String): IntArray? {
    if (!value.startsWith("#") || (value.length != 7 && value.length != 9)) return null
    return try {
        val red = value.substring(1, 3).toInt(16)
        val green = value.substring(3, 5).toInt(16)
        val blue = value.substring(5, 7).toInt(16)
        val alpha = if (value.length == 9) value.substring(7, 9).toInt(16) else 255
        intArrayOf(red, green, blue, alpha)
    } catch (_: NumberFormatException) {
        null
    }
}

private fun composeColor(value: String?, alphaScale: Float = 1f): Color? {
    val components = value?.let(::parseColorComponents) ?: return null
    val alpha = (components[3] * alphaScale).roundToInt().coerceIn(0, 255)
    val argb = ((alpha.toLong() and 0xff) shl 24) or
        ((components[0].toLong() and 0xff) shl 16) or
        ((components[1].toLong() and 0xff) shl 8) or
        (components[2].toLong() and 0xff)
    return Color(argb)
}

private fun androidColor(value: String, alphaScale: Float = 1f): Int {
    val components = parseColorComponents(value) ?: intArrayOf(0, 0, 0, 255)
    val alpha = (components[3] * alphaScale).roundToInt().coerceIn(0, 255)
    return android.graphics.Color.argb(alpha, components[0], components[1], components[2])
}

private fun colorValue(frame: FrameNode, property: String): String? =
    (frame.style.values[property] as? StyleValue.ColorVal)?.value

private fun keywordValue(frame: FrameNode, property: String): String? =
    (frame.style.values[property] as? StyleValue.KeywordVal)?.value

private fun numberValue(frame: FrameNode, property: String): Float? =
    (frame.style.values[property] as? StyleValue.NumberVal)?.value

fun DrawScope.drawDuiFrame(frame: FrameNode, environment: RenderEnvironment) {
    drawRect(Color.White, Offset.Zero, size)
    drawFrame(frame, environment, 1f)
}

private fun DrawScope.drawFrame(frame: FrameNode, environment: RenderEnvironment, inheritedAlpha: Float) {
    val alpha = inheritedAlpha * (numberValue(frame, "opacity") ?: 1f).coerceIn(0f, 1f)
    val transform = frame.style.values["transform"] as? StyleValue.TransformsVal
    val paintBlock: DrawScope.() -> Unit = {
        drawFrameShadows(frame, alpha)
        drawFrameBackground(frame, environment, alpha)
        drawFrameText(frame, alpha)
        val sortedChildren = frame.children.sortedBy { numberValue(it, "zIndex") ?: 0f }
        for (child in sortedChildren) drawFrame(child, environment, alpha)
        drawFrameBorders(frame, alpha)
        drawUnresolvedPlaceholder(frame, alpha)
    }
    if (transform == null) {
        withClipIfNeeded(frame, paintBlock)
    } else {
        val originX = frame.x + frame.width / 2f
        val originY = frame.y + frame.height / 2f
        withTransform({
            for (operation in transform.operations) {
                when (operation.kind) {
                    "translate" -> translate(
                        left = (operation.xLength?.value ?: 0f) * environment.density,
                        top = (operation.yLength?.value ?: 0f) * environment.density,
                    )
                    "scale" -> scale(
                        scaleX = operation.xNumber ?: 1f,
                        scaleY = operation.yNumber ?: 1f,
                        pivot = Offset(originX, originY),
                    )
                    "rotate" -> rotate(
                        degrees = operation.degrees ?: 0f,
                        pivot = Offset(originX, originY),
                    )
                }
            }
        }) {
            withClipIfNeeded(frame, paintBlock)
        }
    }
}

private fun DrawScope.withClipIfNeeded(frame: FrameNode, block: DrawScope.() -> Unit) {
    val overflowX = keywordValue(frame, "overflowX") ?: "visible"
    val overflowY = keywordValue(frame, "overflowY") ?: "visible"
    if (overflowX == "hidden" || overflowX == "clip" || overflowX == "scroll" || overflowX == "auto" ||
        overflowY == "hidden" || overflowY == "clip" || overflowY == "scroll" || overflowY == "auto"
    ) {
        clipRect(frame.x, frame.y, frame.x + frame.width, frame.y + frame.height) { block() }
    } else block()
}

private fun DrawScope.drawFrameBackground(frame: FrameNode, environment: RenderEnvironment, alpha: Float) {
    val shadowColor = colorValue(frame, "shadowColor") ?: "#00000066"
    val shadowX = lengthNumber(frame, "shadowX") ?: 0f
    val shadowY = lengthNumber(frame, "shadowY") ?: 0f
    val shadowBlur = lengthNumber(frame, "shadowBlur") ?: 0f
    if ((frame.style.values.containsKey("shadowX") || frame.style.values.containsKey("shadowColor")) && shadowBlur >= 0f) {
        drawIntoCanvas { canvas ->
            val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
            paint.color = android.graphics.Color.TRANSPARENT
            paint.setShadowLayer(shadowBlur.coerceAtLeast(1f), shadowX, shadowY, androidColor(shadowColor, alpha))
            canvas.nativeCanvas.drawRoundRect(
                frame.x, frame.y, frame.x + frame.width, frame.y + frame.height,
                radius(frame), radius(frame), paint,
            )
        }
    }
    composeColor(colorValue(frame, "background"), alpha)?.let { background ->
        drawRoundRect(
            background,
            Offset(frame.x, frame.y),
            Size(frame.width, frame.height),
            CornerRadius(radius(frame), radius(frame)),
        )
    }
    val dotColor = colorValue(frame, "dotColor")
    if (dotColor != null) {
        val dotRadius = lengthNumber(frame, "dotRadius") ?: environment.density
        val tileWidth = (lengthNumber(frame, "tileWidth") ?: 8f * environment.density).coerceAtLeast(1f)
        val tileHeight = (lengthNumber(frame, "tileHeight") ?: 8f * environment.density).coerceAtLeast(1f)
        val color = composeColor(dotColor, alpha) ?: return
        var y = frame.y
        while (y < frame.y + frame.height) {
            var x = frame.x
            while (x < frame.x + frame.width) {
                drawCircle(color, dotRadius, Offset(x, y))
                x += tileWidth
            }
            y += tileHeight
        }
    }
}

private fun DrawScope.drawFrameShadows(frame: FrameNode, alpha: Float) {
    val text = (frame.style.values["boxShadow"] as? StyleValue.KeywordVal)?.value ?: return
    if (text == "none") return
    for (layer in text.split(',').map { it.trim() }.filter { it.isNotEmpty() }) {
        val parts = layer.split(Regex("\\s+"))
        val lengths = parts.mapNotNull { it.removeSuffix("px").toFloatOrNull() }
        val colorText = parts.firstOrNull { it.startsWith("#") } ?: "#00000066"
        val dx = lengths.getOrElse(0) { 0f }
        val dy = lengths.getOrElse(1) { 0f }
        val blur = lengths.getOrElse(2) { 0f }
        val spread = lengths.getOrElse(3) { 0f }
        composeColor(colorText, alpha)?.let { color ->
            drawRoundRect(
                color,
                Offset(frame.x + dx - spread, frame.y + dy - spread),
                Size(frame.width + spread * 2f, frame.height + spread * 2f),
                CornerRadius(radius(frame), radius(frame)),
            )
        }
    }
}

private fun DrawScope.drawFrameText(frame: FrameNode, alpha: Float) {
    val text = frame.text ?: return
    val fontSize = (frame.style.values["fontSize"] as? StyleValue.LengthVal)?.value?.value ?: 16f
    val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
    paint.textSize = fontSize * 1f
    paint.color = androidColor(colorValue(frame, "color") ?: "#000000", alpha)
    val weight = (numberValue(frame, "fontWeight") ?: 400f).roundToInt()
    paint.typeface = Typeface.create(Typeface.DEFAULT, if (weight >= 600) Typeface.BOLD else Typeface.NORMAL)
    if (keywordValue(frame, "fontStyle") == "italic") paint.textSkewX = -0.25f
    if (keywordValue(frame, "textDecorationLine") == "underline") paint.isUnderlineText = true
    if (keywordValue(frame, "textDecorationLine") == "line-through") paint.isStrikeThruText = true
    val lines = text.split('\n').ifEmpty { listOf(text) }
    val lineHeight = fontSize * 1.2f
    val align = keywordValue(frame, "textAlign") ?: "start"
    drawIntoCanvas { canvas ->
        lines.forEachIndexed { index, line ->
            val measured = paint.measureText(line)
            val tx = when (align) {
                "center" -> frame.x + (frame.width - measured) / 2f
                "end", "right" -> frame.x + frame.width - measured
                else -> frame.x
            }
            val baseline = frame.y + fontSize + index * lineHeight
            canvas.nativeCanvas.drawText(line, tx, baseline, paint)
            if (keywordValue(frame, "textDecorationLine") == "overline") {
                canvas.nativeCanvas.drawLine(tx, frame.y + index * lineHeight + 1f, tx + measured, frame.y + index * lineHeight + 1f, paint)
            }
        }
    }
}

private fun DrawScope.drawFrameBorders(frame: FrameNode, alpha: Float) {
    fun edgeWidth(edge: String): Float = when (edge) {
        "top" -> frame.borderTopWidth
        "right" -> frame.borderRightWidth
        "bottom" -> frame.borderBottomWidth
        else -> frame.borderLeftWidth
    }
    fun edgeColor(edge: String): Color? {
        val value = colorValue(frame, "border${edge.replaceFirstChar { it.uppercase() }}Color")
            ?: colorValue(frame, "borderColor") ?: "#000000"
        return composeColor(value, alpha)
    }
    fun edgeStyle(edge: String): String =
        keywordValue(frame, "border${edge.replaceFirstChar { it.uppercase() }}Style")
            ?: keywordValue(frame, "borderStyle") ?: "solid"

    for (edge in listOf("top", "right", "bottom", "left")) {
        val width = edgeWidth(edge)
        val style = edgeStyle(edge)
        if (width <= 0f || style == "none" || style == "hidden") continue
        val color = edgeColor(edge) ?: continue
        when (edge) {
            "top" -> drawRect(color, Offset(frame.x, frame.y), Size(frame.width, width))
            "bottom" -> drawRect(color, Offset(frame.x, frame.y + frame.height - width), Size(frame.width, width))
            "left" -> {
                val top = frame.borderTopWidth
                val bottom = frame.borderBottomWidth
                drawRect(color, Offset(frame.x, frame.y + top), Size(width, (frame.height - top - bottom).coerceAtLeast(0f)))
            }
            else -> {
                val top = frame.borderTopWidth
                val bottom = frame.borderBottomWidth
                drawRect(color, Offset(frame.x + frame.width - width, frame.y + top), Size(width, (frame.height - top - bottom).coerceAtLeast(0f)))
            }
        }
        if (style == "double" && width >= 6f) {
            val inset = width / 3f
            val line = width / 3f
            when (edge) {
                "top" -> drawRect(Color.White, Offset(frame.x, frame.y + inset), Size(frame.width, line))
                "bottom" -> drawRect(Color.White, Offset(frame.x, frame.y + frame.height - width + inset), Size(frame.width, line))
                "left" -> drawRect(Color.White, Offset(frame.x + inset, frame.y), Size(line, frame.height))
                else -> drawRect(Color.White, Offset(frame.x + frame.width - width + inset, frame.y), Size(line, frame.height))
            }
        }
    }
}

private fun DrawScope.drawUnresolvedPlaceholder(frame: FrameNode, alpha: Float) {
    if (frame.style.unresolved.isEmpty()) return
    val color = Color(0.8f, 0f, 0.6f, alpha)
    drawRect(color, Offset(frame.x, frame.y), Size(frame.width, min(frame.height, 18f)), style = Stroke(2f))
    drawIntoCanvas { canvas ->
        val paint = android.graphics.Paint(android.graphics.Paint.ANTI_ALIAS_FLAG)
        paint.color = android.graphics.Color.argb((255 * alpha).roundToInt(), 128, 0, 96)
        paint.textSize = 10f
        canvas.nativeCanvas.drawText("unresolved", frame.x + 3f, frame.y + 12f, paint)
    }
}

private fun radius(frame: FrameNode): Float {
    val value = frame.style.values["borderRadius"] as? StyleValue.LengthVal
    return value?.value?.value ?: 0f
}

private fun lengthNumber(frame: FrameNode, property: String): Float? =
    (frame.style.values[property] as? StyleValue.LengthVal)?.value?.value
