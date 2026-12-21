package sh.dui.render

import android.widget.ArrayAdapter
import android.widget.Button
import android.widget.CheckBox
import android.widget.EditText
import android.widget.ProgressBar
import android.widget.RadioButton
import android.widget.SeekBar
import android.widget.Spinner
import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.offset
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.nativeCanvas
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.viewinterop.AndroidView
import kotlin.math.max
import kotlin.math.min
import org.json.JSONArray
import org.json.JSONObject

data class SharedTextFont(
    val family: String,
    val size: Double,
    val weight: Double,
    val italic: Boolean,
    val letterSpacing: Double,
)

data class SharedTextStyle(
    val font: SharedTextFont,
    val lineHeight: Double?,
    val whiteSpace: String,
)

data class SharedTextLine(
    val line: Int,
    val text: String,
    val nodeId: String?,
    val x: Double,
    val y: Double,
    val width: Double,
    val height: Double,
    val baseline: Double,
    val style: SharedTextStyle,
)

data class SharedLayoutBox(
    val id: String,
    val kind: String,
    val tag: String?,
    val x: Double,
    val y: Double,
    val width: Double,
    val height: Double,
    val unresolved: List<String>,
    val textLines: List<SharedTextLine>,
    val children: List<SharedLayoutBox>,
)

data class SharedLayoutTree(
    val component: String,
    val viewportWidth: Double,
    val viewportHeight: Double,
    val root: SharedLayoutBox,
) {
    companion object {
        fun parse(json: JSONObject): SharedLayoutTree {
            val viewport = json.optJSONObject("viewport") ?: JSONObject()
            return SharedLayoutTree(
                component = json.optString("component"),
                viewportWidth = viewport.optDouble("width", 390.0),
                viewportHeight = viewport.optDouble("height", 844.0),
                root = parseBox(json.getJSONObject("root")),
            )
        }

        private fun parseBox(json: JSONObject): SharedLayoutBox = SharedLayoutBox(
            id = json.getString("id"),
            kind = json.optString("kind", "element"),
            tag = json.optString("tag").ifEmpty { null },
            x = json.optDouble("x", 0.0),
            y = json.optDouble("y", 0.0),
            width = json.optDouble("width", 0.0),
            height = json.optDouble("height", 0.0),
            unresolved = stringList(json.optJSONArray("unresolved")),
            textLines = json.optJSONArray("textLines")?.let { lines ->
                (0 until lines.length()).map { index -> parseLine(lines.getJSONObject(index)) }
            }.orEmpty(),
            children = json.optJSONArray("children")?.let { children ->
                (0 until children.length()).map { index -> parseBox(children.getJSONObject(index)) }
            }.orEmpty(),
        )

        private fun parseLine(json: JSONObject): SharedTextLine {
            val style = json.optJSONObject("style") ?: JSONObject()
            val font = style.optJSONObject("font") ?: JSONObject()
            return SharedTextLine(
                line = json.optInt("line", 0),
                text = json.optString("text"),
                nodeId = if (json.has("nodeId") && !json.isNull("nodeId")) json.optString("nodeId") else null,
                x = json.optDouble("x", 0.0),
                y = json.optDouble("y", 0.0),
                width = json.optDouble("width", 0.0),
                height = json.optDouble("height", 0.0),
                baseline = json.optDouble("baseline", 0.0),
                style = SharedTextStyle(
                    font = SharedTextFont(
                        family = font.optString("family", "sans-serif"),
                        size = font.optDouble("size", 16.0),
                        weight = font.optDouble("weight", 400.0),
                        italic = font.optBoolean("italic", false),
                        letterSpacing = font.optDouble("letterSpacing", 0.0),
                    ),
                    lineHeight = if (style.has("lineHeight") && !style.isNull("lineHeight")) style.optDouble("lineHeight") else null,
                    whiteSpace = style.optString("whiteSpace", "normal"),
                ),
            )
        }

        private fun stringList(array: JSONArray?): List<String> =
            array?.let { values -> (0 until values.length()).map { values.optString(it) } }.orEmpty()
    }
}

class SharedDiagnostics {
    @Volatile var measuredMissingGlyphs = 0
    @Volatile var paintedMissingGlyphs = 0
    @Volatile var measuredProbeWidth = 0.0
    @Volatile var measuredProbeHeight = 0.0
    @Volatile var measuredProbeAscent = 0.0

    fun reset() {
        measuredMissingGlyphs = 0
        paintedMissingGlyphs = 0
        measuredProbeWidth = 0.0
        measuredProbeHeight = 0.0
        measuredProbeAscent = 0.0
    }
}

private class SharedStyleIndex(
    val model: DuiModel,
    val resolver: StyleResolver,
) {
    val styles = mutableMapOf<String, ResolvedStyle>()
    val fontSizes = mutableMapOf<String, Float>()
    val nodes = mutableMapOf<String, DuiNode>()
    val documentParent: ResolvedStyle

    init {
        val rootDocument = resolver.documentStyle(model.documentStyle?.root)
        val bodyDocument = resolver.documentStyle(model.documentStyle?.body)
        documentParent = ResolvedStyle()
        documentParent.values.putAll(rootDocument.values)
        documentParent.values.putAll(bodyDocument.values)
        documentParent.issues.addAll(rootDocument.issues)
        documentParent.issues.addAll(bodyDocument.issues)
        documentParent.declared.addAll(rootDocument.declared)
        documentParent.declared.addAll(bodyDocument.declared)
        model.components.firstOrNull()?.let { walk(it.root, documentParent, resolver.rootFontSize) }
    }

    private fun walk(node: DuiNode, parent: ResolvedStyle, parentFontSize: Float) {
        nodes[node.id] = node
        when (node.kind) {
            "element" -> {
                val resolved = resolver.resolvedStyle(displayClassDeclarations(node.props) + node.style, node.unresolvedStyle, parent)
                val style = annotateSecondaryAlignmentUnsupported(
                    annotateDecorationDetailsUnsupported(applyUserAgentDefaults(resolved, node.tag, node.role)),
                    sharedLayout = true,
                )
                styles[node.id] = style
                val fontSize = scalar(style, "fontSize", LengthAxis.Font, parentFontSize) ?: parentFontSize
                fontSizes[node.id] = fontSize
                val childParent = style.copyValuesOnly()
                for (child in node.children) walk(child, childParent, fontSize)
            }
            "layer" -> {
                val style = annotateSecondaryAlignmentUnsupported(
                    annotateDecorationDetailsUnsupported(resolver.resolvedStyle(node.style, node.unresolvedStyle, parent)),
                    sharedLayout = true,
                )
                styles[node.id] = style
                val fontSize = scalar(style, "fontSize", LengthAxis.Font, parentFontSize) ?: parentFontSize
                fontSizes[node.id] = fontSize
                for (child in node.children) walk(child, style.copyValuesOnly(), fontSize)
            }
            "text" -> {
                val inherited = inheritedOnly(parent)
                styles[node.id] = inherited
                fontSizes[node.id] = scalar(inherited, "fontSize", LengthAxis.Font, parentFontSize) ?: parentFontSize
            }
            "fragment" -> {
                for (child in node.children) walk(child, parent, parentFontSize)
            }
            else -> {
                styles[node.id] = inheritedOnly(parent)
                fontSizes[node.id] = parentFontSize
            }
        }
    }

    private fun inheritedOnly(parent: ResolvedStyle): ResolvedStyle {
        val values = parent.values.filterKeys { it in StyleResolver.inheritedProperties }.toMutableMap()
        return ResolvedStyle(values, mutableListOf(), parent.declared.intersect(values.keys).toMutableSet())
    }

    private fun scalar(style: ResolvedStyle, property: String, axis: LengthAxis, fontSize: Float): Float? =
        resolver.scalar(style.values[property], axis, fontSize, resolver.environment.viewportWidth, resolver.environment.viewportHeight)

    private fun displayClassDeclarations(props: Map<String, Expr>): List<StyleDeclaration> {
        val document = model.documentStyle ?: return emptyList()
        val names = classNames(props).toSet()
        if (names.isEmpty()) return emptyList()
        val rows = mutableListOf<ClassDisplay>()
        rows.addAll(document.displayClasses["*"].orEmpty())
        model.components.firstOrNull()?.let { rows.addAll(document.displayClasses[it.id].orEmpty()) }
        return rows.filter { it.className in names }.map { it.declaration }
    }

    private fun classNames(props: Map<String, Expr>): List<String> {
        fun strings(value: JsonValue): List<String> = when (value) {
            is JsonValue.StringVal -> value.value.split(' ', '\n', '\t').filter { it.isNotEmpty() }
            is JsonValue.ArrayVal -> value.values.flatMap(::strings)
            else -> emptyList()
        }
        for (key in listOf("className", "class")) {
            val expr = props[key] as? Expr.Literal ?: continue
            return strings(expr.value)
        }
        return emptyList()
    }
}

private data class SharedEdgeLengths(val top: Float = 0f, val right: Float = 0f, val bottom: Float = 0f, val left: Float = 0f)

private val sharedControlTags = setOf("button", "input", "meter", "progress", "select", "textarea")
private val sharedControlBoxProperties = setOf(
    "background", "backgroundColor", "fillLayers", "borderColor", "borderStyle", "borderWidth",
    "borderTopColor", "borderTopStyle", "borderTopWidth", "borderRightColor", "borderRightStyle",
    "borderRightWidth", "borderBottomColor", "borderBottomStyle", "borderBottomWidth",
    "borderLeftColor", "borderLeftStyle", "borderLeftWidth", "borderRadius", "borderTopLeftRadius",
    "borderTopRightRadius", "borderBottomLeftRadius", "borderBottomRightRadius", "boxShadow",
)
private val sharedNativeAppearances = mapOf(
    "button" to setOf("button", "push-button", "square-button"),
    "input" to setOf("textfield", "searchfield", "checkbox", "radio", "range"),
    "meter" to setOf("meter"),
    "progress" to setOf("progress-bar"),
    "select" to setOf("menulist", "menulist-button"),
    "textarea" to setOf("textfield"),
)

@Composable
fun DuiSharedLayoutScene(
    model: DuiModel,
    tree: SharedLayoutTree,
    baseEnvironment: RenderEnvironment,
    unresolvedLabels: Boolean,
    frameStore: FrameStore?,
    diagnostics: SharedDiagnostics,
    glyphCoverageProbe: Boolean,
) {
    val expandedRoot = model.documentStyle?.rootFontSize
    val rootFontSize = if (expandedRoot?.unit == "px" && expandedRoot.value > 0f) expandedRoot.value else 16f
    val resolver = StyleResolver(model.tokens, baseEnvironment, rootFontSize)
    val index = SharedStyleIndex(model, resolver)
    val canvas = sharedCanvasColor(model, index)
    val density = LocalDensity.current.density

    LaunchedEffect(tree, frameStore) {
        frameStore?.clear()
        if (frameStore != null) flattenSharedFrames(tree.root, index, frameStore)
    }
    LaunchedEffect(tree, glyphCoverageProbe) {
        diagnostics.reset()
        diagnostics.paintedMissingGlyphs = paintedMissingGlyphCount(tree.root, index, resolver)
        if (glyphCoverageProbe) {
            val probe = AndroidTextMeasure.measureLayoutText(
                input = GlyphCoverageText,
                family = GlyphCoverageFamily,
                size = 24.0,
                weight = 400.0,
                italic = false,
                letterSpacing = 0.0,
                explicitLineHeight = null,
                whiteSpace = "nowrap",
                availableWidth = 360.0,
            )
            diagnostics.measuredMissingGlyphs = probe.missingGlyphs
            diagnostics.measuredProbeWidth = probe.width
            diagnostics.measuredProbeHeight = probe.height
            diagnostics.measuredProbeAscent = probe.ascent
        }
    }

    SharedFixedBox(
        width = tree.viewportWidth,
        height = tree.viewportHeight,
        modifier = Modifier.fillMaxSize().duiBoxPaint(BoxVisual(fill = canvas)).clipToBounds(),
    ) {
        SharedBoxView(
            box = tree.root,
            parentX = 0.0,
            parentY = 0.0,
            index = index,
            resolver = resolver,
            density = density,
            unresolvedLabels = unresolvedLabels,
            insideSvg = false,
        )
    }
}

private fun flattenSharedFrames(box: SharedLayoutBox, index: SharedStyleIndex, frameStore: FrameStore) {
    val unrenderableCount = index.styles[box.id]?.issues?.count { it.unrenderable } ?: 0
    frameStore.update(box.id, FrameBox(box.id, box.x.toFloat(), box.y.toFloat(), box.width.toFloat(), box.height.toFloat(), box.unresolved.size + unrenderableCount))
    for (child in box.children) flattenSharedFrames(child, index, frameStore)
}

private fun sharedCanvasColor(model: DuiModel, index: SharedStyleIndex): androidx.compose.ui.graphics.Color {
    val rootDocument = index.documentParent
    fun usable(color: androidx.compose.ui.graphics.Color?) = color != null && color.alpha > 0f
    rootDocument.color("background")?.let { if (usable(it)) return it }
    rootDocument.color("backgroundColor")?.let { if (usable(it)) return it }
    val root = model.components.firstOrNull()?.root
    if (root != null) {
        index.styles[root.id]?.color("background")?.let { if (usable(it)) return it }
        index.styles[root.id]?.color("backgroundColor")?.let { if (usable(it)) return it }
    }
    return androidx.compose.ui.graphics.Color.White
}

private fun scalar(index: SharedStyleIndex, resolver: StyleResolver, style: ResolvedStyle, property: String, axis: LengthAxis, fontSize: Float, fallback: String? = null): Float? =
    resolver.scalar(style.values[property], axis, fontSize, resolver.environment.viewportWidth, resolver.environment.viewportHeight)
        ?: fallback?.let { resolver.scalar(style.values[it], axis, fontSize, resolver.environment.viewportWidth, resolver.environment.viewportHeight) }

private fun logicalEdges(index: SharedStyleIndex, resolver: StyleResolver, style: ResolvedStyle, prefix: String, fontSize: Float): SharedEdgeLengths {
    val rtl = style.keyword("writingDirection", "ltr") == "rtl"
    val start = scalar(index, resolver, style, "${prefix}Start", LengthAxis.Horizontal, fontSize) ?: 0f
    val end = scalar(index, resolver, style, "${prefix}End", LengthAxis.Horizontal, fontSize) ?: 0f
    return SharedEdgeLengths(
        top = scalar(index, resolver, style, "${prefix}Top", LengthAxis.Horizontal, fontSize) ?: 0f,
        right = if (rtl) start else end,
        bottom = scalar(index, resolver, style, "${prefix}Bottom", LengthAxis.Horizontal, fontSize) ?: 0f,
        left = if (rtl) end else start,
    )
}

private fun sharedBoxVisual(index: SharedStyleIndex, resolver: StyleResolver, style: ResolvedStyle, fontSize: Float): BoxVisual {
    fun corner(name: String) = scalar(index, resolver, style, name, LengthAxis.Horizontal, fontSize, fallback = "borderRadius") ?: 0f
    val radii = CornerRadii(corner("borderTopLeftRadius"), corner("borderTopRightRadius"), corner("borderBottomRightRadius"), corner("borderBottomLeftRadius"))
    fun edgeWidth(edge: String) = scalar(index, resolver, style, "border${edge}Width", LengthAxis.Horizontal, fontSize, fallback = "borderWidth") ?: 0f
    fun edgeColor(edge: String): androidx.compose.ui.graphics.Color {
        val value = (style.values["border${edge}Color"] ?: style.values["borderColor"]) as? StyleValue.ColorVal
        return value?.let { duiColor(it.value) } ?: androidx.compose.ui.graphics.Color.Black
    }
    fun edgeStyle(edge: String) = ((style.values["border${edge}Style"] ?: style.values["borderStyle"]) as? StyleValue.KeywordVal)?.value ?: "solid"
    fun edge(name: String): BorderEdge? {
        val width = edgeWidth(name)
        val lineStyle = edgeStyle(name)
        if (width <= 0f || lineStyle == "none" || lineStyle == "hidden") return null
        return BorderEdge(width, edgeColor(name), lineStyle)
    }
    val padding = logicalEdges(index, resolver, style, "padding", fontSize)
    return BoxVisual(
        fill = style.color("background") ?: style.color("backgroundColor"),
        radii = radii,
        borders = BorderEdges(edge("Top"), edge("Right"), edge("Bottom"), edge("Left")),
        dotColor = style.color("dotColor"),
        dotRadius = scalar(index, resolver, style, "dotRadius", LengthAxis.Horizontal, fontSize) ?: 1f,
        tileWidth = scalar(index, resolver, style, "tileWidth", LengthAxis.Horizontal, fontSize) ?: 8f,
        tileHeight = scalar(index, resolver, style, "tileHeight", LengthAxis.Vertical, fontSize) ?: 8f,
        fillLayers = (style.values["fillLayers"] as? StyleValue.FillLayersVal)?.value,
        padding = BoxInsets(top = padding.top, right = padding.right, bottom = padding.bottom, left = padding.left),
    )
}

private fun literalString(expr: Expr?): String? = ((expr as? Expr.Literal)?.value as? JsonValue.StringVal)?.value
private fun literalBool(expr: Expr?): Boolean = ((expr as? Expr.Literal)?.value as? JsonValue.Bool)?.value == true

private fun exprText(expr: Expr?): String? = when (val literal = (expr as? Expr.Literal)?.value) {
    is JsonValue.StringVal -> literal.value
    is JsonValue.NumberVal -> if (literal.value % 1.0 == 0.0) literal.value.toInt().toString() else literal.value.toString()
    is JsonValue.Bool -> literal.value.toString()
    else -> null
}

private fun subtreeText(node: DuiNode): String = when (node.kind) {
    "text" -> node.parts.mapNotNull(::exprText).joinToString("")
    else -> node.children.joinToString("") { subtreeText(it) }
}

private fun controlDisplayText(element: DuiNode): String = when (element.tag?.lowercase()) {
    "select" -> {
        val options = element.children.filter { it.kind == "element" && it.tag?.lowercase() == "option" }
        val selected = options.firstOrNull { literalBool(it.props["selected"]) } ?: options.firstOrNull()
        selected?.let(::subtreeText).orEmpty()
    }
    "input" -> exprText(element.props["value"]).orEmpty().ifEmpty { exprText(element.props["placeholder"]).orEmpty() }
    "textarea" -> exprText(element.props["value"]).orEmpty().ifEmpty { exprText(element.props["placeholder"]).orEmpty() }.ifEmpty { subtreeText(element) }
    else -> subtreeText(element)
}

private fun controlAppearance(element: DuiNode, style: ResolvedStyle, resolver: StyleResolver): String {
    val tag = element.tag?.lowercase() ?: return "css"
    if (tag !in sharedControlTags) return "css"
    if (tag == "input" && literalString(element.props["type"])?.lowercase() == "hidden") return "css"
    var authorStyled = false
    for (declaration in element.style) {
        if (declaration.property !in sharedControlBoxProperties) continue
        declaration.whenCondition?.let { if (!resolver.conditionHolds(it)) continue }
        if (declaration.fromSyntax != "userAgent") authorStyled = true
    }
    val appearance = style.keyword("appearance", "")
    if (appearance == "none" || authorStyled) return "css"
    if (appearance == "auto" || sharedNativeAppearances[tag]?.contains(appearance) == true) return "native"
    return "css"
}

@Composable
private fun SharedFixedBox(
    width: Double,
    height: Double,
    modifier: Modifier,
    content: @Composable () -> Unit,
) {
    Layout(content = content, modifier = modifier) { measurables, _ ->
        val widthPx = width.dp.roundToPx()
        val heightPx = height.dp.roundToPx()
        val childConstraints = Constraints(
            minWidth = 0,
            minHeight = 0,
            maxWidth = Constraints.Infinity,
            maxHeight = Constraints.Infinity,
        )
        val placeables = measurables.map { it.measure(childConstraints) }
        layout(widthPx, heightPx) {
            placeables.forEach { it.place(0, 0) }
        }
    }
}

@Composable
private fun SharedFillBox(
    width: Double,
    height: Double,
    content: @Composable () -> Unit,
) {
    Layout(content = content) { measurables, _ ->
        val widthPx = width.dp.roundToPx()
        val heightPx = height.dp.roundToPx()
        val childConstraints = Constraints(
            minWidth = 0,
            minHeight = 0,
            maxWidth = widthPx,
            maxHeight = heightPx,
        )
        val placeables = measurables.map { it.measure(childConstraints) }
        layout(widthPx, heightPx) {
            placeables.forEach { it.place(0, 0) }
        }
    }
}

@Composable
private fun SharedBoxView(
    box: SharedLayoutBox,
    parentX: Double,
    parentY: Double,
    index: SharedStyleIndex,
    resolver: StyleResolver,
    density: Float,
    unresolvedLabels: Boolean,
    insideSvg: Boolean,
) {
    if (insideSvg) return
    if (box.width <= 0.0 || box.height <= 0.0) return
    val node = index.nodes[box.id]
    val element = node?.takeIf { it.kind == "element" }
    val style = index.styles[box.id] ?: ResolvedStyle()
    val fontSize = index.fontSizes[box.id] ?: resolver.rootFontSize
    val tag = element?.tag?.lowercase().orEmpty()
    val isSvg = tag == "svg"
    val isNative = element != null && controlAppearance(element, style, resolver) == "native"
    val visual = sharedBoxVisual(index, resolver, style, fontSize)
    val opacity = style.number("opacity", 1f).coerceIn(0f, 1f)
    val overflowHidden = style.keyword("overflowX", "visible") in setOf("hidden", "clip") || style.keyword("overflowY", "visible") in setOf("hidden", "clip")
    var modifier: Modifier = Modifier
        .offset(x = (box.x - parentX).dp, y = (box.y - parentY).dp)
    if (opacity < 1f) modifier = modifier.alpha(opacity)
    if (!isNative) modifier = modifier.duiBoxPaint(visual)
    if (overflowHidden) modifier = modifier.clipToBounds()

    SharedFixedBox(width = box.width, height = box.height, modifier = modifier) {
        SharedFillBox(width = box.width, height = box.height) {
            if (isNative && element != null) {
                SharedNativeControl(element, controlDisplayText(element))
            } else {
                if (isSvg) {
                    val document = DuiSvgDocument(element!!.tag ?: "svg", element.props, element.children, currentColor = style.color("color") ?: androidx.compose.ui.graphics.Color.Black)
                    DuiSvgCanvas(document, null, density)
                } else if ((tag == "img" || tag == "image") && element != null) {
                    PlaceholderBox(
                        "image resource loading is outside the expanded-model renderer",
                        subject = tag,
                        dark = resolver.environment.colorScheme == "dark",
                        centerLabel = true,
                        modifier = Modifier.fillMaxSize(),
                    )
                }
                if (box.textLines.isNotEmpty()) {
                    SharedTextFragments(box, index, resolver, density)
                } else if (element != null && tag in setOf("input", "textarea", "select")) {
                    SharedControlText(element, box, style, index, resolver, density)
                }
            }
        }
        val orderedChildren = box.children.withIndex().sortedWith(
            compareBy<IndexedValue<SharedLayoutBox>> { child ->
                ((index.styles[child.value.id]?.values?.get("zIndex") as? StyleValue.NumberVal)?.value ?: 0f)
            }.thenBy { it.index },
        ).map { it.value }
        for (child in orderedChildren) {
            if (tag == "select" && child.tag?.lowercase() == "option") continue
            SharedBoxView(
                box = child,
                parentX = box.x,
                parentY = box.y,
                index = index,
                resolver = resolver,
                density = density,
                unresolvedLabels = unresolvedLabels,
                insideSvg = isSvg,
            )
        }
        val styleIssue = style.issues.any {
            it.unrenderable && (
                it.property in SECONDARY_ALIGNMENT_PROPERTIES ||
                    it.property in setOf(
                        "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
                        "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
                    )
                )
        }
        if (unresolvedLabels && (box.unresolved.isNotEmpty() || styleIssue)) {
            SharedFillBox(width = box.width, height = box.height) {
                Box(modifier = Modifier.fillMaxSize().duiDashedIssueOutline())
            }
        }
    }
}

@Composable
private fun SharedTextFragments(
    box: SharedLayoutBox,
    index: SharedStyleIndex,
    resolver: StyleResolver,
    density: Float,
) {
    Canvas(modifier = Modifier.fillMaxSize()) {
        val scale = density
        for (fragment in box.textLines) {
            if (fragment.text.isEmpty()) continue
            val ownerId = fragment.nodeId ?: box.id
            val ownerStyle = index.styles[ownerId] ?: index.styles[box.id] ?: ResolvedStyle()
            val fallbackColor = index.styles[box.id]?.color("color") ?: androidx.compose.ui.graphics.Color.Black
            val color = ownerStyle.color("color") ?: fallbackColor
            val paint = AndroidTextMeasure.paint(
                family = fragment.style.font.family,
                size = fragment.style.font.size * scale,
                weight = fragment.style.font.weight,
                italic = fragment.style.font.italic,
                letterSpacing = fragment.style.font.letterSpacing * scale,
            )
            paint.color = color.toArgb()
            when (ownerStyle.keyword("textDecorationLine", "none")) {
                "underline" -> paint.isUnderlineText = true
                "line-through" -> paint.isStrikeThruText = true
            }
            drawContext.canvas.nativeCanvas.drawText(
                fragment.text,
                (fragment.x * scale).toFloat(),
                (fragment.baseline * scale).toFloat(),
                paint,
            )
        }
    }
}

@Composable
private fun SharedControlText(
    element: DuiNode,
    box: SharedLayoutBox,
    style: ResolvedStyle,
    index: SharedStyleIndex,
    resolver: StyleResolver,
    density: Float,
) {
    val rawText = controlDisplayText(element)
    if (rawText.isEmpty()) return
    val fontSize = index.fontSizes[element.id] ?: resolver.rootFontSize
    val family = style.optionalKeyword("fontFamily") ?: "sans-serif"
    val weight = style.number("fontWeight", 400f).toDouble()
    val italic = style.keyword("fontStyle", "normal") == "italic"
    val letterSpacing = scalar(index, resolver, style, "letterSpacing", LengthAxis.Font, fontSize)?.toDouble() ?: 0.0
    val padding = logicalEdges(index, resolver, style, "padding", fontSize)
    val visual = sharedBoxVisual(index, resolver, style, fontSize)
    val leftInset = padding.left + (visual.borders.left?.width ?: 0f)
    val rightInset = padding.right + (visual.borders.right?.width ?: 0f)
    val maxWidth = max(0f, box.width.toFloat() - leftInset - rightInset).toDouble()
    val text = when (style.keyword("textTransform", "none")) {
        "uppercase" -> rawText.uppercase()
        "lowercase" -> rawText.lowercase()
        "capitalize" -> rawText.split(' ').joinToString(" ") { word -> word.replaceFirstChar { it.uppercase() } }
        else -> rawText
    }
    Canvas(modifier = Modifier.fillMaxSize()) {
        val measured = AndroidTextMeasure.measureLayoutText(
            input = text,
            family = family,
            size = fontSize.toDouble(),
            weight = weight,
            italic = italic,
            letterSpacing = letterSpacing,
            explicitLineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize, box.width.toFloat(), box.height.toFloat())?.toDouble(),
            whiteSpace = style.keyword("whiteSpace", "normal"),
            availableWidth = maxWidth,
        )
        val xLogical = when (style.keyword("textAlign", "start")) {
            "center" -> leftInset + max(0.0, (maxWidth - measured.width) / 2.0).toFloat()
            "right", "end" -> box.width.toFloat() - rightInset - measured.width.toFloat()
            else -> leftInset
        }
        val topLogical = max(0.0, (box.height - measured.height) / 2.0).toFloat()
        val baselineLogical = topLogical + measured.ascent.toFloat()
        val paint = AndroidTextMeasure.paint(family, (fontSize * density).toDouble(), weight, italic, (letterSpacing * density).toDouble())
        paint.color = (style.color("color") ?: androidx.compose.ui.graphics.Color.Black).toArgb()
        when (style.keyword("textDecorationLine", "none")) {
            "underline" -> paint.isUnderlineText = true
            "line-through" -> paint.isStrikeThruText = true
        }
        drawContext.canvas.nativeCanvas.drawText(text, xLogical * density, baselineLogical * density, paint)
    }
}

@Composable
private fun SharedNativeControl(element: DuiNode, text: String) {
    val tag = element.tag?.lowercase().orEmpty()
    val type = literalString(element.props["type"])?.lowercase().orEmpty()
    val disabled = literalBool(element.props["disabled"])
    AndroidView(
        modifier = Modifier.fillMaxSize(),
        factory = { context ->
            when {
                tag == "button" -> Button(context).apply {
                    this.text = text
                    setAllCaps(false)
                    isEnabled = !disabled
                }
                tag == "input" && type == "checkbox" -> CheckBox(context).apply { isChecked = literalBool(element.props["checked"]); isEnabled = !disabled }
                tag == "input" && type == "radio" -> RadioButton(context).apply { isChecked = literalBool(element.props["checked"]); isEnabled = !disabled }
                tag == "input" && type == "range" -> SeekBar(context).apply {
                    max = (((element.props["max"] as? Expr.Literal)?.value as? JsonValue.NumberVal)?.value ?: 100.0).toInt()
                    progress = (((element.props["value"] as? Expr.Literal)?.value as? JsonValue.NumberVal)?.value ?: 0.0).toInt()
                    isEnabled = false
                }
                tag == "input" || tag == "textarea" -> EditText(context).apply {
                    setText(text)
                    isEnabled = !disabled
                    isFocusable = false
                    minHeight = 0
                    minWidth = 0
                }
                tag == "select" -> Spinner(context).apply {
                    adapter = ArrayAdapter(context, android.R.layout.simple_spinner_item, listOf(text)).apply {
                        setDropDownViewResource(android.R.layout.simple_spinner_dropdown_item)
                    }
                    isEnabled = !disabled
                }
                tag == "progress" || tag == "meter" -> ProgressBar(context, null, android.R.attr.progressBarStyleHorizontal).apply {
                    max = (((element.props["max"] as? Expr.Literal)?.value as? JsonValue.NumberVal)?.value ?: 1.0).toInt().coerceAtLeast(1)
                    progress = (((element.props["value"] as? Expr.Literal)?.value as? JsonValue.NumberVal)?.value ?: 0.0).toInt()
                    isEnabled = !disabled
                }
                else -> Button(context).apply { this.text = text; isEnabled = !disabled }
            }
        },
    )
}

const val GlyphCoverageText = "한국어 中文 😀"
const val GlyphCoverageFamily = "Dui Missing Family 31e6f42d, system-ui, sans-serif"

private fun paintedMissingGlyphCount(root: SharedLayoutBox, index: SharedStyleIndex, resolver: StyleResolver): Int {
    var total = 0
    fun walk(box: SharedLayoutBox, insideSvg: Boolean) {
        if (insideSvg) return
        for (fragment in box.textLines) {
            val paint = AndroidTextMeasure.paint(
                fragment.style.font.family,
                fragment.style.font.size,
                fragment.style.font.weight,
                fragment.style.font.italic,
                fragment.style.font.letterSpacing,
            )
            total += AndroidTextMeasure.missingGlyphCount(fragment.text, paint)
        }
        val node = index.nodes[box.id]
        if (node?.kind == "element" && box.textLines.isEmpty() && node.tag?.lowercase() in setOf("input", "textarea", "select")) {
            val text = controlDisplayText(node)
            if (text.isNotEmpty()) {
                val style = index.styles[node.id] ?: ResolvedStyle()
                val fontSize = index.fontSizes[node.id] ?: resolver.rootFontSize
                val paint = AndroidTextMeasure.paint(
                    style.optionalKeyword("fontFamily") ?: "sans-serif",
                    fontSize.toDouble(),
                    style.number("fontWeight", 400f).toDouble(),
                    style.keyword("fontStyle", "normal") == "italic",
                    0.0,
                )
                total += AndroidTextMeasure.missingGlyphCount(text, paint)
            }
        }
        val isSvg = node?.tag?.lowercase() == "svg"
        for (child in box.children) walk(child, isSvg)
    }
    walk(root, false)
    return total
}
