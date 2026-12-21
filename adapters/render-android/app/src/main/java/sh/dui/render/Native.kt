package sh.dui.render

import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.ExperimentalLayoutApi
import androidx.compose.foundation.layout.FlowRow
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.absolutePadding
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.heightIn
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.foundation.layout.wrapContentWidth
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.verticalScroll
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.layout.SubcomposeLayout
import androidx.compose.ui.layout.layout
import androidx.compose.ui.layout.onGloballyPositioned
import androidx.compose.ui.layout.positionInRoot
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontStyle
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.text.style.TextDecoration
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.zIndex
import kotlin.math.max
import kotlin.math.min

data class FrameBox(val id: String, val x: Float, val y: Float, val width: Float, val height: Float, val issueCount: Int = 0)

class FrameStore {
    private val frames = linkedMapOf<String, FrameBox>()
    @Synchronized fun update(id: String, box: FrameBox) { frames[id] = box }
    @Synchronized fun clear() { frames.clear() }
    @Synchronized fun snapshot(): List<FrameBox> = frames.values.sortedBy { it.id }
}

private data class RenderedNode(
    val id: String,
    val style: ResolvedStyle,
    val intrinsic: Boolean,
    val content: @Composable () -> Unit,
)

private data class PlacementContext(
    val suppressMargins: Boolean = false,
    val suppressPositionOffsets: Boolean = false,
    val suppressBlockFillWidth: Boolean = false,
    val stretchHorizontal: Boolean = false,
    val stretchVertical: Boolean = false,
    val fillWidthProposal: Boolean = false,
    val fillHeightProposal: Boolean = false,
    val containerWidth: Float? = null,
    val containerHeight: Float? = null,
    val flexMainHorizontal: Boolean? = null,
)

private fun Modifier.outOfFlow(): Modifier = layout { measurable, _ ->
    val placeable = measurable.measure(Constraints())
    layout(0, 0) { placeable.place(0, 0) }
}

@Composable
fun DuiExpandedScene(
    model: DuiModel,
    baseEnvironment: RenderEnvironment,
    unresolvedLabels: Boolean,
    frameStore: FrameStore?,
) {
    val expandedRoot = model.documentStyle?.rootFontSize
    val rootFontSizeProven = expandedRoot?.unit == "px" && expandedRoot.value > 0f
    val rootFontSize = if (rootFontSizeProven) expandedRoot?.value ?: 16f else 16f
    val resolver = StyleResolver(model.tokens, baseEnvironment, rootFontSize)
    val rootDocument = resolver.documentStyle(model.documentStyle?.root)
    val bodyDocument = resolver.documentStyle(model.documentStyle?.body)
    val documentParent = ResolvedStyle()
    documentParent.values.putAll(rootDocument.values)
    documentParent.values.putAll(bodyDocument.values)
    documentParent.issues.addAll(rootDocument.issues)
    documentParent.issues.addAll(bodyDocument.issues)
    val component = model.components.firstOrNull()
    val renderer = NativeRenderer(model, resolver, documentParent, rootFontSize, unresolvedLabels, frameStore)
    val canvas = renderer.canvasColor(component) ?: androidx.compose.ui.graphics.Color.White
    val density = LocalDensity.current.density
    Box(modifier = Modifier.fillMaxSize().duiBoxPaint(BoxVisual(fill = canvas))) {
        if (component != null) {
            renderer.NodeView(
                node = component.root,
                parent = documentParent,
                placement = PlacementContext(containerWidth = baseEnvironment.viewportWidth, containerHeight = baseEnvironment.viewportHeight),
                parentFontSize = resolver.rootFontSize,
                density = density,
            )?.content?.invoke()
        } else {
            PlaceholderBox("unrenderable: model has no root component", subject = "unrenderable", dark = baseEnvironment.colorScheme == "dark")
        }
        val fallbacks = buildList {
            if (baseEnvironment.colorSchemeUnproven) add("unresolved: colorScheme: document color scheme - Document color scheme is unproven; using the visible light fallback")
            if (!rootFontSizeProven) add("unresolved: rootFontSize: document root font size - Document root font size is unproven; using the visible 16px fallback")
        }
        if (fallbacks.isNotEmpty() && unresolvedLabels) {
            Box(modifier = Modifier.fillMaxSize().duiDashedIssueOutline())
            Box(modifier = Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-2).dp).outOfFlow()) {
                UnresolvedBadge(fallbacks.size, fallbacks.joinToString("\n"))
            }
        }
    }
}

private class NativeRenderer(
    val model: DuiModel,
    val resolver: StyleResolver,
    val documentParent: ResolvedStyle,
    val documentFontSize: Float,
    val unresolvedLabels: Boolean,
    val frameStore: FrameStore?,
) {
    val viewportWidth = resolver.environment.viewportWidth
    val viewportHeight = resolver.environment.viewportHeight

    fun canvasColor(component: DuiComponent?): androidx.compose.ui.graphics.Color? {
        val rootDocument = resolver.documentStyle(model.documentStyle?.root)
        val bodyDocument = resolver.documentStyle(model.documentStyle?.body)
        fun usable(color: androidx.compose.ui.graphics.Color?) = color != null && color.alpha > 0f
        rootDocument.color("background")?.let { if (usable(it)) return it }
        bodyDocument.color("background")?.let { if (usable(it)) return it }
        val root = component?.root
        if (root != null && root.kind == "element") {
            styleForElement(root, documentParent).color("background")?.let { if (usable(it)) return it }
        }
        return null
    }

    fun NodeView(node: DuiNode, parent: ResolvedStyle, placement: PlacementContext, parentFontSize: Float, density: Float): RenderedNode? {
        return when (node.kind) {
            "element" -> {
                if (node.module != null) {
                    val style = ResolvedStyle()
                    style.issues.add(RenderIssue("element", node.tag.orEmpty(), "external package component from ${node.module} has no expanded platform implementation", true))
                    placeholderNode(node.id, "unrenderable: ${node.tag}", style, density, "unrenderable")
                } else {
                    val style = applyingMotion(styleForElement(node, parent), node.id)
                    if (style.keyword("display", "") == "none") null
                    else elementView(node.id, node.tag ?: "div", node.props, node.children, style, parent, placement, parentFontSize, density)
                }
            }
            "layer" -> {
                val style = applyingMotion(annotateUnrenderable(resolver.resolvedStyle(node.style, parent = parent), "layer"), node.id)
                if (style.keyword("display", "") == "none") null
                else elementView(node.id, "layer", emptyMap(), node.children, style, parent, placement, parentFontSize, density)
            }
            "text" -> {
                val style = inheritedOnly(parent)
                val content: @Composable () -> Unit = { TextNodeView(node, parent, parentFontSize, density) }
                RenderedNode(node.id, style, true) { content() }
            }
            "fragment" -> {
                val children = node.children.mapNotNull { NodeView(it, parent, placement, parentFontSize, density) }
                RenderedNode(node.id, ResolvedStyle(), false) {
                    Column {
                        children.forEach { child -> child.content() }
                    }
                }
            }
            "placeholder" -> placeholderNode(node.id, node.reason ?: "placeholder", ResolvedStyle(), density, node.subject ?: "placeholder", placement.stretchHorizontal || placement.fillWidthProposal)
            else -> {
                val style = ResolvedStyle()
                style.issues.add(RenderIssue(node.kind, node.id, "unsupported node kind in expanded input", true))
                placeholderNode(node.id, "unrenderable: ${node.kind}", style, density, "unrenderable")
            }
        }
    }

    private fun placeholderNode(id: String, reason: String, style: ResolvedStyle, density: Float, subject: String, centerLabel: Boolean = false): RenderedNode {
        return RenderedNode(id, style, true) {
            IssueOverlay(style, unresolvedLabels) {
                PlaceholderBox(
                    reason,
                    subject = subject,
                    dark = resolver.environment.colorScheme == "dark",
                    reserveBadgeEnd = unresolvedLabels && style.issues.isNotEmpty(),
                    centerLabel = centerLabel,
                    modifier = frameReporter(id, density, style.issues.size),
                )
            }
        }
    }

    private fun inheritedOnly(parent: ResolvedStyle): ResolvedStyle {
        val values = parent.values.filterKeys { it in StyleResolver.inheritedProperties }.toMutableMap()
        return ResolvedStyle(values, mutableListOf(), parent.declared.intersect(values.keys).toMutableSet())
    }

    private fun styleForElement(node: DuiNode, parent: ResolvedStyle): ResolvedStyle {
        val resolved = resolver.resolvedStyle(displayClassDeclarations(node.props) + node.style, node.unresolvedStyle, parent)
        return annotateUnrenderable(applyUserAgentDefaults(resolved, node.tag, node.role), node.tag ?: "element")
    }

    private fun applyingMotion(input: ResolvedStyle, id: String): ResolvedStyle {
        for (motion in model.motion.filter { it.target == id }) {
            activeMotionValue(motion, resolver, resolver.rootFontSize)?.let {
                input.values[motion.property] = it
                input.declared.add(motion.property)
            }
        }
        return input
    }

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

    private fun scalar(style: ResolvedStyle, property: String, axis: LengthAxis, fontSize: Float, fallback: String? = null, containerWidth: Float? = null, containerHeight: Float? = null): Float? {
        val width = containerWidth ?: viewportWidth
        val height = containerHeight ?: viewportHeight
        return resolver.scalar(style.values[property], axis, fontSize, width, height)
            ?: fallback?.let { resolver.scalar(style.values[it], axis, fontSize, width, height) }
    }

    private fun logicalEdges(style: ResolvedStyle, prefix: String, fontSize: Float, containerWidth: Float?): EdgeLengths {
        val rtl = style.keyword("writingDirection", "ltr") == "rtl"
        val start = scalar(style, "${prefix}Start", LengthAxis.Horizontal, fontSize, containerWidth = containerWidth) ?: 0f
        val end = scalar(style, "${prefix}End", LengthAxis.Horizontal, fontSize, containerWidth = containerWidth) ?: 0f
        return EdgeLengths(
            top = scalar(style, "${prefix}Top", LengthAxis.Horizontal, fontSize, containerWidth = containerWidth) ?: 0f,
            right = if (rtl) start else end,
            bottom = scalar(style, "${prefix}Bottom", LengthAxis.Horizontal, fontSize, containerWidth = containerWidth) ?: 0f,
            left = if (rtl) end else start,
        )
    }

    private fun presentationRole(tag: String, props: Map<String, Expr>): String? = when (tag.lowercase()) {
        "a" -> "link"
        "input" -> "textField"
        "button" -> "button"
        "img", "image" -> "image"
        else -> null
    }

    private fun literalString(expr: Expr?): String? = ((expr as? Expr.Literal)?.value as? JsonValue.StringVal)?.value
    private fun literalBool(expr: Expr?): Boolean = ((expr as? Expr.Literal)?.value as? JsonValue.Bool)?.value == true

    private fun controlChildren(tag: String, props: Map<String, Expr>, children: List<DuiNode>): List<DuiNode> {
        val lowered = tag.lowercase()
        if (lowered == "select") {
            val options = children.filter { it.kind == "element" && it.tag?.lowercase() == "option" }
            val selected = options.firstOrNull { literalBool(it.props["selected"]) } ?: options.firstOrNull()
            return selected?.let { listOf(it) }.orEmpty()
        }
        if (lowered == "input") {
            val text = literalString(props["value"])?.takeIf { it.isNotEmpty() } ?: literalString(props["placeholder"])
            return text?.takeIf { it.isNotEmpty() }?.let {
                listOf(DuiNode(kind = "text", id = "control-value", parts = listOf(Expr.Literal(JsonValue.StringVal(it)))))
            }.orEmpty()
        }
        return children
    }

    private fun userAgentDisplay(tag: String, role: String?): String {
        if (role == "text" || role == "link") return "inline"
        if (role == "button" || role == "textField" || role == "image") return "inline-block"
        return when (tag.lowercase()) {
            "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "em", "i", "kbd", "label", "mark", "q", "rp", "rt", "ruby", "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr", "option" -> "inline"
            "input", "select", "textarea", "button", "img", "svg" -> "inline-block"
            else -> "block"
        }
    }

    private fun effectiveDisplay(style: ResolvedStyle, tag: String, role: String? = null) = style.optionalKeyword("display") ?: userAgentDisplay(tag, role)

    private fun layoutDirection(style: ResolvedStyle, tag: String, role: String? = null): String {
        when (val direction = style.optionalKeyword("direction")) {
            "row", "column", "overlay" -> return direction
            "row-reverse" -> return "row"
            "column-reverse" -> return "column"
        }
        return when (effectiveDisplay(style, tag, role)) {
            "flex", "inline-flex" -> "row"
            "grid", "inline-grid" -> "grid"
            else -> "block"
        }
    }

    private fun presentationStyle(node: DuiNode, parent: ResolvedStyle): ResolvedStyle = when (node.kind) {
        "element" -> styleForElement(node, parent)
        "layer" -> resolver.resolvedStyle(node.style, parent = parent)
        else -> ResolvedStyle()
    }

    private fun isInlinePresentation(node: DuiNode, style: ResolvedStyle): Boolean = when (node.kind) {
        "text", "placeholder" -> true
        "element" -> effectiveDisplay(style, node.tag ?: "div", node.role) in setOf("inline", "inline-block", "inline-flex")
        "fragment" -> node.children.all { isInlinePresentation(it, presentationStyle(it, style)) }
        "layer" -> false
        else -> true
    }

    private fun usesCustomFlexLayout(style: ResolvedStyle, childStyles: List<ResolvedStyle>, direction: String): Boolean {
        if (direction != "row" && direction != "column") return false
        val wrap = style.keyword("wrap", "nowrap") == "wrap"
        val complex = childStyles.any { child ->
            child.number("shrink", 1f) != 1f || ((child.values["flexBasis"] as? StyleValue.LengthVal)?.value?.value ?: 0f) != 0f
        }
        val hasAlignContent = style.optionalKeyword("alignContent") in SUPPORTED_ALIGN_CONTENT
        val hasWrappedAlignSelf = wrap && childStyles.any { it.optionalKeyword("alignSelf") in SUPPORTED_JUSTIFY_ITEMS }
        return complex || hasAlignContent || hasWrappedAlignSelf || (wrap && childStyles.any { it.number("grow", 0f) != 0f })
    }

    private fun elementView(
        id: String,
        tag: String,
        props: Map<String, Expr>,
        children: List<DuiNode>,
        style: ResolvedStyle,
        parent: ResolvedStyle,
        placement: PlacementContext,
        parentFontSize: Float,
        density: Float,
    ): RenderedNode {
        val fontSize = scalar(style, "fontSize", LengthAxis.Font, parentFontSize) ?: parentFontSize
        val isSvg = tag.lowercase() == "svg"
        val svgDocument = if (isSvg) DuiSvgDocument(tag, props, children, currentColor = style.color("color") ?: androidx.compose.ui.graphics.Color.Black) else null
        svgDocument?.unsupported?.forEach { problem ->
            if (style.issues.none { it.property == "svg" && it.text == problem }) {
                style.issues.add(RenderIssue("svg", problem, "the bounded native vector painter cannot draw this source fact exactly", true))
            }
        }
        val layoutChildren = if (isSvg) emptyList() else controlChildren(tag, props, children)
        val childParent = style.copyValuesOnly()
        val presentations = layoutChildren.map { it to presentationStyle(it, childParent) }
        val absolutePairs = presentations.filter {
            val position = it.second.keyword("position", "static")
            position == "absolute" || position == "fixed"
        }
        val normalPairs = presentations - absolutePairs.toSet()
        val direction = layoutDirection(style, tag, presentationRole(tag, props))
        val custom = usesCustomFlexLayout(style, normalPairs.map { it.second }, direction)
        val hasExplicitGridTracks = (style.values["gridTemplateColumns"] as? StyleValue.TracksVal)?.tracks?.isNotEmpty() == true &&
            (style.values["gridTemplateRows"] as? StyleValue.TracksVal)?.tracks?.isNotEmpty() == true
        val definiteWidth = scalar(style, "width", LengthAxis.Horizontal, fontSize) != null || style.keyword("width", "") == "fill" || placement.fillWidthProposal || placement.stretchHorizontal
        val definiteHeight = scalar(style, "height", LengthAxis.Vertical, fontSize) != null || style.keyword("height", "") == "fill" || placement.fillHeightProposal || placement.stretchVertical
        val inlineFlow = direction == "block" && normalPairs.isNotEmpty() && normalPairs.all { isInlinePresentation(it.first, it.second) }
        val ownWidth = scalar(style, "width", LengthAxis.Horizontal, fontSize) ?: placement.containerWidth
        val ownHeight = scalar(style, "height", LengthAxis.Vertical, fontSize) ?: placement.containerHeight
        val normalChildren = normalPairs.mapNotNull { (child, childStyle) ->
            val childInlineAlign = when (direction) {
                "grid", "block" -> effectiveJustifySelf(childStyle, style)
                else -> effectiveAlignSelf(childStyle, style)
            }
            val childBlockAlign = effectiveAlignSelf(childStyle, style)
            val blockUsesJustify = direction == "block" && (style.has("justifyItems") || childStyle.has("justifySelf"))
            val childStretchHorizontal = if (inlineFlow) {
                false
            } else {
                when (direction) {
                    "grid" -> (hasExplicitGridTracks || definiteWidth) && childInlineAlign == "stretch"
                    "row" -> false
                    "column" -> definiteWidth && childBlockAlign == "stretch"
                    "block" -> definiteWidth && (if (blockUsesJustify) childInlineAlign == "stretch" else childBlockAlign == "stretch")
                    else -> false
                }
            }
            val childStretchVertical = if (inlineFlow) {
                false
            } else {
                when (direction) {
                    "grid" -> hasExplicitGridTracks && childBlockAlign == "stretch"
                    "row" -> definiteHeight && childBlockAlign == "stretch"
                    else -> false
                }
            }
            val suppressBlockFill = when (direction) {
                "grid" -> childInlineAlign != "stretch"
                "column" -> childBlockAlign != "stretch"
                "block" -> blockUsesJustify && childInlineAlign != "stretch"
                else -> false
            }
            NodeView(child, childParent, PlacementContext(
                suppressMargins = custom,
                suppressBlockFillWidth = suppressBlockFill,
                stretchHorizontal = childStretchHorizontal,
                stretchVertical = childStretchVertical,
                fillWidthProposal = direction == "row" && childHasPureGrow(child, childParent),
                fillHeightProposal = direction == "column" && childHasPureGrow(child, childParent),
                containerWidth = ownWidth,
                containerHeight = ownHeight,
                flexMainHorizontal = direction == "row",
            ), fontSize, density)
        }
        val absoluteChildren = absolutePairs.mapNotNull { (child, _) ->
            NodeView(child, childParent, PlacementContext(
                suppressPositionOffsets = true,
                containerWidth = ownWidth,
                containerHeight = ownHeight,
            ), fontSize, density)
        }
        val fillLayers = (style.values["fillLayers"] as? StyleValue.FillLayersVal)?.value
        fillLayers?.layers?.forEach { layer ->
            fillLayerUnsupportedReason(layer)?.let { reason ->
                if (style.issues.none { it.property == "fillLayers" && it.reason == reason }) {
                    style.issues.add(RenderIssue("fillLayers", "fillLayers", reason, true))
                }
            }
        }
        val padding = logicalEdges(style, "padding", fontSize, placement.containerWidth)
        val visual = boxVisual(style, fontSize, padding)
        val border = borderInsets(visual)
        val margin = logicalEdges(style, "margin", fontSize, placement.containerWidth)
        val widthPercentIsFill = ((style.values["width"] as? StyleValue.LengthVal)?.takeIf { it.value.unit == "percent" }?.value?.value == 100f)
        val containerFillWidth = scalar(style, "width", LengthAxis.Horizontal, fontSize) != null || widthPercentIsFill ||
            style.keyword("width", "") == "fill" || placement.fillWidthProposal ||
            (style.keyword("width", "") != "fit" && placement.stretchHorizontal) ||
            (style.keyword("width", "") != "fit" && effectiveDisplay(style, tag) in setOf("block", "flex", "grid"))
        val containerFillHeight = scalar(style, "height", LengthAxis.Vertical, fontSize) != null ||
            style.keyword("height", "") == "fill" || placement.fillHeightProposal || placement.stretchVertical
        val content: @Composable () -> Unit = {
            if (svgDocument != null) {
                DuiSvgCanvas(svgDocument, frameStore, density)
            } else {
                ContainerContent(direction, style, normalChildren, custom, inlineFlow, fontSize, containerFillWidth, containerFillHeight)
            }
        }
        val nodeContent: @Composable () -> Unit = {
            IssueOverlay(style, unresolvedLabels) {
                Box(modifier = elementOuterModifier(id, tag, style, visual, padding, border, margin, fontSize, placement, density, svgDocument?.intrinsicWidth, svgDocument?.intrinsicHeight)) {
                    var innerModifier = Modifier.absolutePadding(
                        left = (padding.left + border.left).dp,
                        top = (padding.top + border.top).dp,
                        right = (padding.right + border.right).dp,
                        bottom = (padding.bottom + border.bottom).dp,
                    )
                    if (scrollsHorizontally(style)) innerModifier = innerModifier.horizontalScroll(rememberScrollState())
                    if (scrollsVertically(style)) innerModifier = innerModifier.verticalScroll(rememberScrollState())
                    Box(modifier = innerModifier) { content() }
                    absoluteChildren.forEach { child -> PositionedChild(child, fontSize) }
                }
            }
        }
        return RenderedNode(id, style, false, nodeContent)
    }

    private fun pureGrowStyle(style: ResolvedStyle): Boolean {
        val basis = (style.values["flexBasis"] as? StyleValue.LengthVal)?.value?.value ?: 0f
        return style.number("grow", 0f) > 0f && style.number("shrink", 1f) == 1f && (!style.has("flexBasis") || basis == 0f)
    }

    private fun childHasPureGrow(node: DuiNode, parent: ResolvedStyle): Boolean = pureGrowStyle(presentationStyle(node, parent))

    private data class EdgeLengths(val top: Float, val right: Float, val bottom: Float, val left: Float)

    private fun borderInsets(visual: BoxVisual) = EdgeLengths(
        top = visual.borders.top?.width ?: 0f,
        right = visual.borders.right?.width ?: 0f,
        bottom = visual.borders.bottom?.width ?: 0f,
        left = visual.borders.left?.width ?: 0f,
    )

    private fun boxVisual(style: ResolvedStyle, fontSize: Float, padding: EdgeLengths): BoxVisual {
        fun corner(name: String) = scalar(style, name, LengthAxis.Horizontal, fontSize, fallback = "borderRadius") ?: 0f
        val radii = CornerRadii(corner("borderTopLeftRadius"), corner("borderTopRightRadius"), corner("borderBottomRightRadius"), corner("borderBottomLeftRadius"))
        fun edgeWidth(edge: String) = scalar(style, "border${edge}Width", LengthAxis.Horizontal, fontSize, fallback = "borderWidth") ?: 0f
        fun edgeColor(edge: String): androidx.compose.ui.graphics.Color {
            val value = (style.values["border${edge}Color"] ?: style.values["borderColor"]) as? StyleValue.ColorVal
            return value?.let { duiColor(it.value) } ?: androidx.compose.ui.graphics.Color.Black
        }
        fun edgeStyle(edge: String) = ((style.values["border${edge}Style"] ?: style.values["borderStyle"]) as? StyleValue.KeywordVal)?.value ?: "solid"
        fun edge(name: String): BorderEdge? {
            val width = edgeWidth(name)
            val edgeStyleValue = edgeStyle(name)
            if (width <= 0f || edgeStyleValue == "none" || edgeStyleValue == "hidden") return null
            return BorderEdge(width, edgeColor(name), edgeStyleValue)
        }
        return BoxVisual(
            fill = style.color("background"),
            radii = radii,
            borders = BorderEdges(edge("Top"), edge("Right"), edge("Bottom"), edge("Left")),
            dotColor = style.color("dotColor"),
            dotRadius = scalar(style, "dotRadius", LengthAxis.Horizontal, fontSize) ?: 1f,
            tileWidth = scalar(style, "tileWidth", LengthAxis.Horizontal, fontSize) ?: 8f,
            tileHeight = scalar(style, "tileHeight", LengthAxis.Vertical, fontSize) ?: 8f,
            fillLayers = (style.values["fillLayers"] as? StyleValue.FillLayersVal)?.value,
            padding = BoxInsets(top = padding.top, right = padding.right, bottom = padding.bottom, left = padding.left),
        )
    }

    private fun elementOuterModifier(
        id: String,
        tag: String,
        style: ResolvedStyle,
        visual: BoxVisual,
        padding: EdgeLengths,
        border: EdgeLengths,
        margin: EdgeLengths,
        fontSize: Float,
        placement: PlacementContext,
        density: Float,
        intrinsicWidth: Float? = null,
        intrinsicHeight: Float? = null,
    ): Modifier {
        var modifier: Modifier = Modifier
        if (!placement.suppressMargins) {
            modifier = modifier.absolutePadding(left = margin.left.dp, top = margin.top.dp, right = margin.right.dp, bottom = margin.bottom.dp)
        }
        val borderBox = style.keyword("boxSizing", "content-box") == "border-box"
        fun outerWidth(value: Float) = if (borderBox) value else value + padding.left + padding.right + border.left + border.right
        fun outerHeight(value: Float) = if (borderBox) value else value + padding.top + padding.bottom + border.top + border.bottom
        var width = (scalar(style, "width", LengthAxis.Horizontal, fontSize) ?: intrinsicWidth)?.let(::outerWidth)
        var height = (scalar(style, "height", LengthAxis.Vertical, fontSize) ?: intrinsicHeight)?.let(::outerHeight)
        var widthPercentIsFill = false
        (style.values["width"] as? StyleValue.LengthVal)?.takeIf { it.value.unit == "percent" }?.let { length ->
            if (length.value.value == 100f) {
                width = null
                widthPercentIsFill = true
            } else {
                placement.containerWidth?.let { width = outerWidth(length.value.value * it / 100f) }
            }
        }
        (style.values["height"] as? StyleValue.LengthVal)?.takeIf { it.value.unit == "percent" }?.let { length ->
            placement.containerHeight?.let { height = outerHeight(length.value.value * it / 100f) }
        }
        if (width == null && placement.flexMainHorizontal == true && !pureGrowStyle(style)) scalar(style, "flexBasis", LengthAxis.Horizontal, fontSize)?.let { width = outerWidth(it) }
        if (height == null && placement.flexMainHorizontal == false && !pureGrowStyle(style)) scalar(style, "flexBasis", LengthAxis.Vertical, fontSize)?.let { height = outerHeight(it) }
        val minWidth = scalar(style, "minWidth", LengthAxis.Horizontal, fontSize)?.let(::outerWidth)
        val maxWidth = scalar(style, "maxWidth", LengthAxis.Horizontal, fontSize)?.let(::outerWidth)
        val minHeight = scalar(style, "minHeight", LengthAxis.Vertical, fontSize)?.let(::outerHeight)
        val maxHeight = scalar(style, "maxHeight", LengthAxis.Vertical, fontSize)?.let(::outerHeight)
        val display = effectiveDisplay(style, tag)
        val widthKeyword = style.keyword("width", "")
        val heightKeyword = style.keyword("height", "")
        val fillWidth = widthKeyword != "fit" && (
            placement.fillWidthProposal ||
                widthPercentIsFill ||
                widthKeyword == "fill" ||
                (!placement.suppressBlockFillWidth && width == null && display in setOf("block", "flex", "grid"))
            )
        val fillHeight = placement.fillHeightProposal || heightKeyword == "fill"
        if (minWidth != null && maxWidth != null) modifier = modifier.widthIn(min = minWidth.dp, max = maxWidth.dp)
        else if (minWidth != null) modifier = modifier.widthIn(min = minWidth.dp)
        else if (maxWidth != null) modifier = modifier.widthIn(max = maxWidth.dp)
        if (minHeight != null && maxHeight != null) modifier = modifier.heightIn(min = minHeight.dp, max = maxHeight.dp)
        else if (minHeight != null) modifier = modifier.heightIn(min = minHeight.dp)
        else if (maxHeight != null) modifier = modifier.heightIn(max = maxHeight.dp)
        width?.let {
            modifier = modifier.wrapContentWidth(align = Alignment.Start, unbounded = true).width(it.dp)
        }
        height?.let {
            modifier = modifier.wrapContentHeight(align = Alignment.Top, unbounded = true).height(it.dp)
        }
        if (widthKeyword == "fit" && width == null) modifier = modifier.wrapContentWidth(align = Alignment.Start)
        if (heightKeyword == "fit" && height == null) modifier = modifier.wrapContentHeight(align = Alignment.Top)
        if (width == null && !fillWidth && !placement.stretchHorizontal && effectiveDisplay(style, tag).startsWith("inline")) modifier = modifier.wrapContentWidth(align = Alignment.Start, unbounded = true)
        if (height == null && !fillHeight && !placement.stretchVertical) modifier = modifier.wrapContentHeight(align = Alignment.Top, unbounded = true)
        if (fillWidth && width == null) modifier = modifier.fillMaxWidth()
        if (fillHeight && height == null) modifier = modifier.fillMaxHeight()
        if (placement.stretchHorizontal && width == null && widthKeyword != "fit") modifier = modifier.fillMaxWidth()
        if (placement.stretchVertical && height == null && heightKeyword != "fit") modifier = modifier.fillMaxHeight()
        if (style.has("opacity")) modifier = modifier.alpha(style.number("opacity", 1f).coerceIn(0f, 1f))
        modifier = modifier.duiBoxPaint(visual)
        if (clipsOverflow(style)) modifier = modifier.clipToBounds()
        if (!placement.suppressPositionOffsets && style.keyword("position", "static") == "relative") {
            val x = (scalar(style, "left", LengthAxis.Horizontal, fontSize) ?: 0f) - (scalar(style, "right", LengthAxis.Horizontal, fontSize) ?: 0f)
            val y = (scalar(style, "top", LengthAxis.Vertical, fontSize) ?: 0f) - (scalar(style, "bottom", LengthAxis.Vertical, fontSize) ?: 0f)
            if (x != 0f || y != 0f) modifier = modifier.offset(x = x.dp, y = y.dp)
        }
        if (style.has("zIndex")) modifier = modifier.zIndex(style.number("zIndex", 0f))
        return modifier.then(frameReporter(id, density, style.issues.size))
    }

    private fun scrollsHorizontally(style: ResolvedStyle) = style.keyword("overflowX", "visible") in setOf("scroll", "auto")
    private fun scrollsVertically(style: ResolvedStyle) = style.keyword("overflowY", "visible") in setOf("scroll", "auto")
    private fun clipsOverflow(style: ResolvedStyle) =
        style.keyword("overflowX", "visible") in setOf("hidden", "clip") || style.keyword("overflowY", "visible") in setOf("hidden", "clip")

    @Composable
    private fun PositionedChild(child: RenderedNode, fontSize: Float) {
        val style = child.style
        val left = scalar(style, "left", LengthAxis.Horizontal, fontSize)
        val right = scalar(style, "right", LengthAxis.Horizontal, fontSize)
        val top = scalar(style, "top", LengthAxis.Vertical, fontSize)
        val bottom = scalar(style, "bottom", LengthAxis.Vertical, fontSize)
        val alignment = when {
            bottom != null && right != null -> Alignment.BottomEnd
            bottom != null -> Alignment.BottomStart
            right != null -> Alignment.TopEnd
            else -> Alignment.TopStart
        }
        Box(modifier = Modifier.fillMaxSize()) {
            Box(modifier = Modifier.align(alignment).absolutePadding(
                left = (left ?: 0f).dp,
                top = (top ?: 0f).dp,
                right = (right ?: 0f).dp,
                bottom = (bottom ?: 0f).dp,
            ).zIndex(style.number("zIndex", 0f))) {
                child.content()
            }
        }
    }

    @OptIn(ExperimentalLayoutApi::class)
    @Composable
    private fun ContainerContent(direction: String, style: ResolvedStyle, children: List<RenderedNode>, custom: Boolean, inlineFlow: Boolean, fontSize: Float, fillWidth: Boolean, fillHeight: Boolean) {
        var containerModifier: Modifier = Modifier
        if (fillWidth) containerModifier = containerModifier.fillMaxWidth()
        if (fillHeight) containerModifier = containerModifier.fillMaxHeight()
        val ordered = children.withIndex().sortedWith(compareBy<IndexedValue<RenderedNode>> { it.value.style.number("order", 0f) }.thenBy { it.index }).map { it.value }
        fun percentGap(property: String, axis: LengthAxis, base: Float): Float? {
            val raw = style.values[property] ?: style.values["gap"] ?: return null
            return (raw as? StyleValue.LengthVal)?.takeIf { it.value.unit == "percent" }?.let { base * it.value.value / 100f }
        }
        val widthBasis = scalar(style, "width", LengthAxis.Horizontal, fontSize) ?: viewportWidth
        val heightBasis = scalar(style, "height", LengthAxis.Vertical, fontSize) ?: viewportHeight
        val rowGap = percentGap("rowGap", LengthAxis.Vertical, heightBasis) ?: scalar(style, "rowGap", LengthAxis.Vertical, fontSize) ?: scalar(style, "gap", LengthAxis.Vertical, fontSize) ?: 0f
        val columnGap = percentGap("columnGap", LengthAxis.Horizontal, widthBasis) ?: scalar(style, "columnGap", LengthAxis.Horizontal, fontSize) ?: scalar(style, "gap", LengthAxis.Horizontal, fontSize) ?: 0f
        if (custom && (direction == "row" || direction == "column")) {
            DuiFlexLayout(direction == "row", style.keyword("wrap", "nowrap") == "wrap", style, ordered, resolver, fontSize, containerModifier)
            return
        }
        if (inlineFlow) {
            val inlineArrangement = when (style.keyword("textAlign", "start")) {
                "center" -> Arrangement.Center
                "end", "right" -> Arrangement.End
                else -> Arrangement.Start
            }
            FlowRow(modifier = containerModifier, horizontalArrangement = inlineArrangement, verticalArrangement = Arrangement.spacedBy(0.dp)) {
                ordered.forEach { child -> child.content() }
            }
            return
        }
        when (direction) {
            "row" -> {
                val arrangement = horizontalArrangement(style, columnGap)
                val alignment = when (style.keyword("alignItems", "stretch")) {
                    "center" -> Alignment.CenterVertically
                    "end" -> Alignment.Bottom
                    else -> Alignment.Top
                }
                if (style.keyword("wrap", "nowrap") == "wrap") {
                    FlowRow(
                        modifier = containerModifier,
                        horizontalArrangement = arrangement,
                        verticalArrangement = Arrangement.spacedBy(rowGap.dp),
                    ) {
                        ordered.forEach { child -> child.content() }
                    }
                } else if (columnGap > 0f && ordered.none { pureGrowStyle(it.style) }) {
                    Box(modifier = containerModifier) {
                        Row(modifier = Modifier.fillMaxHeight().wrapContentWidth(Alignment.Start, unbounded = true), horizontalArrangement = arrangement, verticalAlignment = alignment) {
                            ordered.forEach { child ->
                                val grow = child.style.number("grow", 0f)
                                val pureGrow = pureGrowStyle(child.style)
                                val childAlign = rowChildAlignment(child.style, style)
                                var childModifier: Modifier = Modifier
                                if (childAlign != null) childModifier = childModifier.align(childAlign)
                                if (pureGrow) childModifier = childModifier.weight(grow)
                                if (childModifier != Modifier) Box(modifier = childModifier) { child.content() } else child.content()
                            }
                        }
                    }
                } else Row(modifier = containerModifier, horizontalArrangement = arrangement, verticalAlignment = alignment) {
                    ordered.forEach { child ->
                        val grow = child.style.number("grow", 0f)
                        val pureGrow = pureGrowStyle(child.style)
                        val childAlign = rowChildAlignment(child.style, style)
                        var childModifier: Modifier = Modifier
                        if (childAlign != null) childModifier = childModifier.align(childAlign)
                        if (pureGrow) childModifier = childModifier.weight(grow)
                        if (childModifier != Modifier) Box(modifier = childModifier) { child.content() } else child.content()
                    }
                }
            }
            "overlay" -> Box {
                ordered.forEach { child -> Box(modifier = Modifier.zIndex(child.style.number("zIndex", 0f))) { child.content() } }
            }
            "grid" -> GridContent(style, ordered, rowGap, columnGap, fontSize, containerModifier)
            else -> {
                val arrangement = verticalArrangement(style, rowGap)
                val blockUsesJustify = direction == "block" && (style.has("justifyItems") || ordered.any { it.style.has("justifySelf") })
                val containerAlignKey = if (blockUsesJustify) {
                    style.optionalKeyword("justifyItems") ?: "stretch"
                } else {
                    style.keyword("alignItems", "stretch")
                }
                val alignment = horizontalAlignmentFor(containerAlignKey)
                Column(modifier = containerModifier, verticalArrangement = arrangement, horizontalAlignment = alignment) {
                    ordered.forEach { child ->
                        val grow = child.style.number("grow", 0f)
                        val pureGrow = pureGrowStyle(child.style)
                        val childAlign = columnChildAlignment(child.style, style, useJustify = blockUsesJustify)
                        var childModifier: Modifier = Modifier
                        if (childAlign != null) childModifier = childModifier.align(childAlign)
                        if (pureGrow) childModifier = childModifier.weight(grow)
                        if (childModifier != Modifier) Box(modifier = childModifier) { child.content() } else child.content()
                    }
                }
            }
        }
    }

    private fun verticalAlignmentFor(keyword: String): Alignment.Vertical = when (keyword) {
        "center" -> Alignment.CenterVertically
        "end" -> Alignment.Bottom
        else -> Alignment.Top
    }

    private fun horizontalAlignmentFor(keyword: String): Alignment.Horizontal = when (keyword) {
        "center" -> Alignment.CenterHorizontally
        "end" -> Alignment.End
        else -> Alignment.Start
    }

    private fun rowChildAlignment(childStyle: ResolvedStyle, containerStyle: ResolvedStyle): Alignment.Vertical? {
        if (childStyle.optionalKeyword("alignSelf") == null) return null
        return verticalAlignmentFor(effectiveAlignSelf(childStyle, containerStyle))
    }

    private fun columnChildAlignment(childStyle: ResolvedStyle, containerStyle: ResolvedStyle, useJustify: Boolean): Alignment.Horizontal? {
        if (useJustify) {
            if (childStyle.optionalKeyword("justifySelf") == null && containerStyle.optionalKeyword("justifyItems") == null) return null
            return horizontalAlignmentFor(effectiveJustifySelf(childStyle, containerStyle))
        }
        if (childStyle.optionalKeyword("alignSelf") == null) return null
        return horizontalAlignmentFor(effectiveAlignSelf(childStyle, containerStyle))
    }

    private fun gridCellAlignment(inlineAlign: String, blockAlign: String): Alignment {
        val horizontal = when (inlineAlign) {
            "center" -> 1
            "end" -> 2
            else -> 0
        }
        val vertical = when (blockAlign) {
            "center" -> 1
            "end" -> 2
            else -> 0
        }
        return when (vertical * 3 + horizontal) {
            0 -> Alignment.TopStart
            1 -> Alignment.TopCenter
            2 -> Alignment.TopEnd
            3 -> Alignment.CenterStart
            4 -> Alignment.Center
            5 -> Alignment.CenterEnd
            6 -> Alignment.BottomStart
            7 -> Alignment.BottomCenter
            else -> Alignment.BottomEnd
        }
    }

    private fun horizontalArrangement(style: ResolvedStyle, gap: Float): Arrangement.Horizontal = when (style.keyword("justifyContent", "start")) {
        "center" -> Arrangement.Center
        "end" -> Arrangement.End
        "spaceBetween" -> Arrangement.SpaceBetween
        "spaceAround" -> Arrangement.SpaceAround
        "spaceEvenly" -> Arrangement.SpaceEvenly
        else -> if (gap > 0f) Arrangement.spacedBy(gap.dp) else Arrangement.Start
    }

    private fun verticalArrangement(style: ResolvedStyle, gap: Float): Arrangement.Vertical = when (style.keyword("justifyContent", "start")) {
        "center" -> Arrangement.Center
        "end" -> Arrangement.Bottom
        "spaceBetween" -> Arrangement.SpaceBetween
        "spaceAround" -> Arrangement.SpaceAround
        "spaceEvenly" -> Arrangement.SpaceEvenly
        else -> if (gap > 0f) Arrangement.spacedBy(gap.dp) else Arrangement.Top
    }

    @Composable
    private fun GridContent(style: ResolvedStyle, children: List<RenderedNode>, rowGap: Float, columnGap: Float, fontSize: Float, containerModifier: Modifier) {
        val columnTracks = (style.values["gridTemplateColumns"] as? StyleValue.TracksVal)?.tracks.orEmpty()
        val rowTracks = (style.values["gridTemplateRows"] as? StyleValue.TracksVal)?.tracks.orEmpty()
        if (columnTracks.isEmpty() || rowTracks.isEmpty()) {
            Column(
                modifier = containerModifier,
                verticalArrangement = Arrangement.spacedBy(rowGap.dp),
                horizontalAlignment = horizontalAlignmentFor(style.optionalKeyword("justifyItems") ?: "stretch"),
            ) {
                children.forEach { child ->
                    val inlineAlign = effectiveJustifySelf(child.style, style)
                    Box(
                        modifier = Modifier.fillMaxWidth(),
                        contentAlignment = gridCellAlignment(inlineAlign, "start"),
                    ) {
                        child.content()
                    }
                }
            }
            return
        }
        val width = scalar(style, "width", LengthAxis.Horizontal, fontSize) ?: viewportWidth
        val height = scalar(style, "height", LengthAxis.Vertical, fontSize) ?: viewportHeight
        val columns = gridTrackSizes(columnTracks, width, LengthAxis.Horizontal, fontSize)
        val rows = gridTrackSizes(rowTracks, height, LengthAxis.Vertical, fontSize)
        Box(modifier = containerModifier) {
            children.forEachIndexed { index, child ->
                val column = index % columns.size
                val row = index / columns.size
                if (row < rows.size) {
                    val x = columns.take(column).sum() + column * columnGap
                    val y = rows.take(row).sum() + row * rowGap
                    val inlineAlign = effectiveJustifySelf(child.style, style)
                    val blockAlign = effectiveAlignSelf(child.style, style)
                    Box(
                        modifier = Modifier.offset(x = x.dp, y = y.dp).width(columns[column].dp).height(rows[row].dp),
                        contentAlignment = gridCellAlignment(inlineAlign, blockAlign),
                    ) {
                        child.content()
                    }
                }
            }
        }
    }

    private fun gridTrackSizes(tracks: List<GridTrack>, available: Float, axis: LengthAxis, fontSize: Float): List<Float> {
        fun lengthValue(length: LengthValue) = resolver.resolveLength(length, axis, fontSize, viewportWidth, viewportHeight)
        fun minimum(track: GridTrack): Float = when (track.kind) {
            "length" -> track.length?.let(::lengthValue) ?: 0f
            "minmax" -> track.min?.let(::minimum) ?: 0f
            else -> 0f
        }
        fun weight(track: GridTrack): Float = when {
            track.kind == "fr" -> track.fr ?: 1f
            track.kind == "minmax" && track.max?.kind == "fr" -> track.max.fr ?: 1f
            track.kind == "auto" -> 1f
            else -> 0f
        }
        val minimums = tracks.map(::minimum)
        val weights = tracks.map(::weight)
        val fixed = minimums.zip(weights).filter { it.second == 0f }.sumOf { it.first.toDouble() }.toFloat()
        val remaining = max(0f, available - fixed)
        val totalWeight = weights.sum()
        return tracks.indices.map { index ->
            if (weights[index] > 0f && totalWeight > 0f) max(minimums[index], remaining * weights[index] / totalWeight) else minimums[index]
        }
    }

    @Composable
    private fun TextNodeView(node: DuiNode, parent: ResolvedStyle, parentFontSize: Float, density: Float) {
        val parts = mutableListOf<String>()
        val issues = mutableListOf<RenderIssue>()
        for (part in node.parts) {
            when (part) {
                is Expr.Literal -> when (val value = part.value) {
                    is JsonValue.StringVal -> parts.add(value.value)
                    is JsonValue.NumberVal -> parts.add(if (value.value % 1.0 == 0.0) value.value.toInt().toString() else value.value.toString())
                    is JsonValue.Bool -> parts.add(value.value.toString())
                    else -> Unit
                }
                is Expr.Opaque -> {
                    parts.add("[${part.text}]")
                    issues.add(RenderIssue("text", part.text, "text expression did not expand to a string"))
                }
                Expr.Undefined -> Unit
                else -> {
                    parts.add("[unresolved expression]")
                    issues.add(RenderIssue("text", "expression", "text expression did not expand to a string"))
                }
            }
        }
        val style = inheritedOnly(parent)
        style.issues.addAll(issues)
        val fontSize = scalar(style, "fontSize", LengthAxis.Font, parentFontSize) ?: parentFontSize
        val foreground = style.color("color") ?: androidx.compose.ui.graphics.Color.Black
        var joined = parts.joinToString("")
        joined = when (style.keyword("textTransform", "none")) {
            "uppercase" -> joined.uppercase()
            "lowercase" -> joined.lowercase()
            "capitalize" -> joined.split(' ').joinToString(" ") { word -> word.replaceFirstChar { it.uppercase() } }
            else -> joined
        }
        val familyText = style.optionalKeyword("fontFamily").orEmpty().lowercase()
        val family = when {
            "mono" in familyText -> FontFamily.Monospace
            "serif" in familyText && "sans" !in familyText -> FontFamily.Serif
            else -> FontFamily.Default
        }
        val lineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize, viewportWidth, viewportHeight)
        val decoration = when (style.keyword("textDecorationLine", "none")) {
            "underline" -> TextDecoration.Underline
            "line-through" -> TextDecoration.LineThrough
            else -> TextDecoration.None
        }
        val alignment = when (style.keyword("textAlign", "start")) {
            "center" -> TextAlign.Center
            "end", "right" -> TextAlign.End
            else -> TextAlign.Start
        }
        val nowrap = style.keyword("whiteSpace", "normal") == "nowrap"
        IssueOverlay(style, unresolvedLabels) {
            Text(
                joined,
                modifier = frameReporter(node.id, density, style.issues.size),
                color = foreground,
                fontSize = fontSize.sp,
                fontFamily = family,
                fontWeight = FontWeight(style.number("fontWeight", 400f).toInt().coerceIn(1, 1000)),
                fontStyle = if (style.keyword("fontStyle", "normal") == "italic") FontStyle.Italic else FontStyle.Normal,
                letterSpacing = (scalar(style, "letterSpacing", LengthAxis.Font, fontSize) ?: 0f).sp,
                lineHeight = (lineHeight ?: fontSize * 1.2f).sp,
                textAlign = alignment,
                textDecoration = decoration,
                softWrap = !nowrap,
                maxLines = if (nowrap) 1 else Int.MAX_VALUE,
            )
        }
    }

    private fun annotateUnrenderable(input: ResolvedStyle, tag: String): ResolvedStyle {
        annotateDecorationDetailsUnsupported(input)
        annotateSecondaryAlignmentUnsupported(input, sharedLayout = false, containerDirection = layoutDirection(input, tag))
        fun add(property: String, text: String, reason: String) {
            if (input.issues.none { it.property == property && it.text == text && it.unrenderable }) input.issues.add(RenderIssue(property, text, reason, true))
        }
        val display = input.keyword("display", "block")
        if (display in setOf("inline", "inline-block", "contents", "table", "table-cell", "table-row", "list-item", "inline-grid")) {
            add("display", display, "Compose has no exact CSS $display layout; drawn with the nearest native container")
        }
        val direction = input.optionalKeyword("direction")
        if (direction in setOf("row-reverse", "column-reverse")) {
            add("direction", direction!!, "Compose native stack has no reversed flex axis; use shared layout for exact order")
        }
        if (listOf("gridTemplateColumns", "gridTemplateRows", "gridColumnStart", "gridColumnSpan", "gridRowStart", "gridRowSpan", "gridColumnMinimum").any(input::has)) {
            add("grid", "grid placement", "Compose has no CSS grid equivalent; explicit tracks use a bounded approximation")
        }
        val position = input.keyword("position", "static")
        if (position == "sticky") add("position", position, "Compose has no document-scroll sticky positioning in a static capture")
        if (position == "fixed") add("position", position, "fixed positioning is viewport-relative rather than parent-relative in this renderer")
        for (margin in listOf("marginTop", "marginBottom", "marginStart", "marginEnd")) {
            if (input.optionalKeyword(margin) == "auto") add(margin, "auto", "Compose has no direct auto-margin API outside the custom flex path")
        }
        if (input.has("transform")) add("transform", "transform", "ordered transform matrices with CSS origins have no single native Compose equivalent")
        if (input.has("backdropBlur")) add("backdropBlur", "backdropBlur", "Compose does not expose an exact per-element backdrop blur radius")
        if (input.has("isolation")) add("isolation", input.keyword("isolation", ""), "Compose has no explicit CSS stacking-context isolation API")
        if (input.has("borderCollapse")) add("borderCollapse", input.keyword("borderCollapse", ""), "Compose has no CSS table border-collapse model")
        if (input.has("verticalAlign")) add("verticalAlign", input.keyword("verticalAlign", ""), "Compose has no inline-level vertical-align outside text baselines")
        if (input.has("boxShadow")) add("boxShadow", input.keyword("boxShadow", "boxShadow"), "CSS shadow lists, spread and inset shadows are not representable by one Compose shadow")
        if (tag == "img" || tag == "image") add("content", tag, "image resource loading is outside the expanded-model renderer")
        return input
    }

    private fun frameReporter(id: String, density: Float, issueCount: Int = 0): Modifier = Modifier.onGloballyPositioned { coordinates ->
        val store = frameStore ?: return@onGloballyPositioned
        val position = coordinates.positionInRoot()
        store.update(id, FrameBox(id, position.x / density, position.y / density, coordinates.size.width / density, coordinates.size.height / density, issueCount))
    }

    @Composable
    private fun IssueOverlay(style: ResolvedStyle, enabled: Boolean, content: @Composable () -> Unit) {
        if (!enabled || style.issues.isEmpty()) {
            content()
            return
        }
        Box {
            content()
            Box(modifier = Modifier.matchParentSize().duiDashedIssueOutline())
            Box(modifier = Modifier.align(Alignment.TopEnd).offset(x = 4.dp, y = (-2).dp).outOfFlow()) {
                UnresolvedBadge(style.issues.size, style.issues.joinToString("\n") { it.detail })
            }
        }
    }
}

@Composable
private fun DuiFlexLayout(
    horizontal: Boolean,
    wrapping: Boolean,
    style: ResolvedStyle,
    children: List<RenderedNode>,
    resolver: StyleResolver,
    fontSize: Float,
    modifier: Modifier = Modifier,
) {
    SubcomposeLayout(modifier = modifier) { constraints ->
        val availableWidth = if (constraints.maxWidth == Constraints.Infinity) resolver.environment.viewportWidth.dp.toPx() else constraints.maxWidth.toFloat()
        val availableHeight = if (constraints.maxHeight == Constraints.Infinity) resolver.environment.viewportHeight.dp.toPx() else constraints.maxHeight.toFloat()
        val availableMain = if (horizontal) availableWidth else availableHeight
        val availableCross = if (horizontal) availableHeight else availableWidth
        fun scalar(values: Map<String, StyleValue>, property: String, axis: LengthAxis): Float? =
            resolver.scalar(values[property], axis, fontSize, availableWidth / density, availableHeight / density)
        val gapDp = (if (horizontal) scalar(style.values, "columnGap", LengthAxis.Horizontal) else scalar(style.values, "rowGap", LengthAxis.Vertical))
            ?: scalar(style.values, "gap", if (horizontal) LengthAxis.Horizontal else LengthAxis.Vertical) ?: 0f
        val crossGapDp = (if (horizontal) scalar(style.values, "rowGap", LengthAxis.Vertical) else scalar(style.values, "columnGap", LengthAxis.Horizontal))
            ?: scalar(style.values, "gap", if (horizontal) LengthAxis.Vertical else LengthAxis.Horizontal) ?: 0f
        val gap = gapDp.dp.toPx()
        val crossGap = crossGapDp.dp.toPx()
        data class Item(val index: Int, val node: RenderedNode, var placeable: androidx.compose.ui.layout.Placeable, val style: ResolvedStyle, val order: Int, val grow: Float, val shrink: Float)
        val items = children.mapIndexedNotNull { index, node ->
            val childStyle = node.style
            if (childStyle.keyword("display", "") == "none") return@mapIndexedNotNull null
            val basis = scalar(childStyle.values, "flexBasis", if (horizontal) LengthAxis.Horizontal else LengthAxis.Vertical)
            val basisPx = basis?.dp?.toPx()?.toInt()?.coerceAtLeast(0)
            val childConstraints = if (horizontal) {
                Constraints(maxWidth = basisPx ?: Constraints.Infinity, maxHeight = Constraints.Infinity)
            } else {
                Constraints(maxWidth = Constraints.Infinity, maxHeight = basisPx ?: Constraints.Infinity)
            }
            val measurable = subcompose("measure-${node.id}-$index") { node.content() }.firstOrNull()
                ?: return@mapIndexedNotNull null
            val placeable = measurable.measure(childConstraints)
            Item(index, node, placeable, childStyle, childStyle.number("order", 0f).toInt(), childStyle.number("grow", 0f), childStyle.number("shrink", 1f))
        }.sortedWith(compareBy<Item> { it.order }.thenBy { it.index })
        data class Line(val items: MutableList<Item>, var itemsMain: Float, var cross: Float)
        val lines = mutableListOf<Line>()
        for (item in items) {
            val main = (if (horizontal) item.placeable.width else item.placeable.height).toFloat()
            val cross = (if (horizontal) item.placeable.height else item.placeable.width).toFloat()
            val line = lines.lastOrNull()
            val needed = if (line == null || line.items.isEmpty()) main else line.itemsMain + gap * line.items.size + main
            if (!wrapping || line == null || line.items.isEmpty() || needed <= availableMain + 0.5f) {
                if (line == null) lines.add(Line(mutableListOf(item), main, cross))
                else {
                    line.items.add(item)
                    line.itemsMain += main
                    line.cross = max(line.cross, cross)
                }
            } else lines.add(Line(mutableListOf(item), main, cross))
        }
        val justify = style.keyword("justifyContent", "start")
        val alignContent = effectiveAlignContent(style)
        val hasBoundedCross = if (horizontal) constraints.hasBoundedHeight else constraints.hasBoundedWidth
        val distribution = distributeFlexLines(
            lineCrossSizes = lines.map { it.cross },
            availableCross = if (hasBoundedCross) availableCross else lines.sumOf { it.cross.toDouble() }.toFloat() + crossGap * (lines.size - 1).coerceAtLeast(0),
            crossGap = crossGap,
            alignContent = alignContent,
        )
        val positions = mutableListOf<Triple<Item, Float, Float>>()
        var farthestMain = 0f
        for ((lineIndex, line) in lines.withIndex()) {
            val lineCross = if (!wrapping && lines.size == 1 && hasBoundedCross && alignContent == "start") {
                max(distribution.lineCrossSizes[lineIndex], availableCross)
            } else {
                distribution.lineCrossSizes[lineIndex]
            }
            val lineOffset = distribution.lineOffsets[lineIndex]
            val free = (availableMain - line.itemsMain - gap * (line.items.size - 1).coerceAtLeast(0)).coerceAtLeast(0f)
            var itemGap = gap
            var cursor = when (justify) {
                "center" -> free / 2f
                "end" -> free
                "spaceEvenly" -> { itemGap += free / (line.items.size + 1); itemGap }
                else -> 0f
            }
            if (justify == "spaceBetween" && line.items.size > 1) itemGap += free / (line.items.size - 1)
            if (justify == "spaceAround" && line.items.isNotEmpty()) {
                itemGap += free / line.items.size
                cursor = itemGap / 2f
            }
            for (item in line.items) {
                val itemAlign = effectiveAlignSelf(item.style, style)
                val crossProp = if (horizontal) "height" else "width"
                val hasExplicitCross = scalar(item.style.values, crossProp, if (horizontal) LengthAxis.Vertical else LengthAxis.Horizontal) != null ||
                    item.style.keyword(crossProp, "") == "fit"
                val currentCross = (if (horizontal) item.placeable.height else item.placeable.width).toFloat()
                if (itemAlign == "stretch" && !hasExplicitCross && lineCross > currentCross + 0.5f) {
                    val fixedCross = lineCross.toInt().coerceAtLeast(0)
                    val stretchConstraints = if (horizontal) {
                        Constraints(
                            minWidth = item.placeable.width,
                            maxWidth = item.placeable.width,
                            minHeight = fixedCross,
                            maxHeight = fixedCross,
                        )
                    } else {
                        Constraints(
                            minWidth = fixedCross,
                            maxWidth = fixedCross,
                            minHeight = item.placeable.height,
                            maxHeight = item.placeable.height,
                        )
                    }
                    val stretched = subcompose("stretch-${item.node.id}-${item.index}") { item.node.content() }.firstOrNull()
                    if (stretched != null) {
                        item.placeable = stretched.measure(stretchConstraints)
                    }
                }
                val main = (if (horizontal) item.placeable.width else item.placeable.height).toFloat()
                val cross = (if (horizontal) item.placeable.height else item.placeable.width).toFloat()
                val crossPosition = lineOffset + alignedOffset(lineCross, cross, itemAlign)
                positions.add(Triple(item, cursor, crossPosition))
                farthestMain = max(farthestMain, cursor + main)
                cursor += main + itemGap
            }
        }
        val useAvailableCross = hasBoundedCross && (style.has("alignContent") || style.keyword("alignItems", "stretch") == "stretch")
        val finalCross = if (useAvailableCross) max(availableCross, distribution.contentCross) else distribution.contentCross
        val width = if (horizontal) availableMain else finalCross
        val height = if (horizontal) finalCross else availableMain
        layout(width.toInt().coerceAtLeast(0), height.toInt().coerceAtLeast(0)) {
            positions.sortedBy { it.first.index }.forEach { (item, mainPos, crossPos) ->
                val x = if (horizontal) mainPos else crossPos
                val y = if (horizontal) crossPos else mainPos
                item.placeable.place(x.toInt(), y.toInt())
            }
        }
    }
}
