import Foundation
import CoreGraphics
import UIKit

struct EdgeSizes {
    var top: Double = 0
    var right: Double = 0
    var bottom: Double = 0
    var left: Double = 0

    var horizontal: Double { left + right }
    var vertical: Double { top + bottom }
}

struct TextRun {
    var text: String
    var frame: CGRect
    var lineIndex: Int
    var baseline: Double
}

final class RenderBox {
    let id: String
    let kind: String
    let role: String?
    var style: ComputedStyle
    var frame: CGRect = .zero
    var margin: EdgeSizes = EdgeSizes()
    var padding: EdgeSizes = EdgeSizes()
    var border: EdgeSizes = EdgeSizes()
    var children: [RenderBox] = []
    var textRuns: [TextRun] = []
    var placeholder: String?
    var scrollOffset: CGPoint = .zero
    var stackingIndex: Int = 0

    init(id: String, kind: String, role: String?, style: ComputedStyle) {
        self.id = id
        self.kind = kind
        self.role = role
        self.style = style
    }

    var contentRect: CGRect {
        CGRect(x: frame.minX + border.left + padding.left,
               y: frame.minY + border.top + padding.top,
               width: max(0, frame.width - border.horizontal - padding.horizontal),
               height: max(0, frame.height - border.vertical - padding.vertical))
    }

    var outerRect: CGRect {
        frame.insetBy(dx: -margin.left, dy: -margin.top).offsetBy(dx: 0, dy: 0).union(frame.offsetBy(dx: margin.right - frame.width, dy: margin.bottom - frame.height))
    }

    func find(_ id: String) -> RenderBox? {
        if self.id == id { return self }
        for child in children {
            if let found = child.find(id) { return found }
        }
        return nil
    }
}

struct LayoutOutput {
    var box: RenderBox?
    var intrinsic: CGSize
}

final class LayoutEngine {
    let model: SourceModel
    let environment: RenderEnvironment
    let tokens: [String: StyleValue]
    let motionByTarget: [String: [Motion]]

    init(model: SourceModel, environment: RenderEnvironment) {
        self.model = model
        self.environment = environment
        var tokens: [String: StyleValue] = [:]
        for token in model.tokens ?? [] { tokens[token.id] = token.value }
        self.tokens = tokens
        var motions: [String: [Motion]] = [:]
        for motion in model.motion ?? [] { motions[motion.target, default: []].append(motion) }
        self.motionByTarget = motions
    }

    func layout() -> RenderBox? {
        guard let component = model.components.first else { return nil }
        let rootStyle = styleForNode(component.root, parent: nil)
        var box = layoutNode(component.root, parentStyle: nil, x: 0, y: 0, availableWidth: environment.size.width, availableHeight: environment.size.height, forceFill: true)?.box
        if box == nil {
            let fallback = RenderBox(id: "root", kind: "element", role: nil, style: rootStyle)
            fallback.frame = CGRect(x: 0, y: 0, width: environment.size.width, height: environment.size.height)
            box = fallback
        }
        box?.frame = CGRect(x: 0, y: 0, width: environment.size.width, height: environment.size.height)
        return box
    }

    func styleForNode(_ node: Node, parent: ComputedStyle?) -> ComputedStyle {
        let declarations: [StyleDeclaration]?
        switch node {
        case .element(let element): declarations = element.style
        case .layer(_, let style, _): declarations = style
        default: declarations = nil
        }
        var computed = computeStyle(declarations: declarations, parent: parent, tokens: tokens, environment: environment)
        for motion in motionByTarget[node.id] ?? [] {
            if let value = activeMotionValue(motion, environment: environment) {
                computed = computed.replacing(motion.property, with: value)
            }
        }
        return computed
    }

    func fontSize(for style: ComputedStyle, parentSize: Double) -> Double {
        guard let value = style.value("fontSize") else { return parentSize }
        let context = LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: parentSize, emBase: parentSize, percentBase: parentSize)
        return resolveLengthValue(value, context: context) ?? parentSize
    }

    func edgeSizes(prefix: String, style: ComputedStyle, percentBase: Double, fontSize: Double, writingDirection: String) -> EdgeSizes {
        func length(_ property: String) -> Double? {
            guard let value = style.value(property) else { return nil }
            return resolveLengthValue(value, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase))
        }
        var result = EdgeSizes()
        result.top = length(prefix + "Top") ?? 0
        result.bottom = length(prefix + "Bottom") ?? 0
        let start = length(prefix + "Start") ?? 0
        let end = length(prefix + "End") ?? 0
        if writingDirection == "rtl" {
            result.right = start
            result.left = end
        } else {
            result.left = start
            result.right = end
        }
        return result
    }

    func marginEdges(style: ComputedStyle, percentBase: Double, fontSize: Double, writingDirection: String, availableWidth: Double) -> EdgeSizes {
        func value(_ property: String) -> Double? {
            guard let raw = style.value(property) else { return nil }
            if case .keyword(let keyword) = raw, keyword == "auto" { return -Double.greatestFiniteMagnitude }
            return resolveLengthValue(raw, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase))
        }
        var result = EdgeSizes()
        result.top = value("marginTop") ?? 0
        result.bottom = value("marginBottom") ?? 0
        let start = value("marginStart") ?? 0
        let end = value("marginEnd") ?? 0
        if writingDirection == "rtl" {
            result.right = start
            result.left = end
        } else {
            result.left = start
            result.right = end
        }
        return result
    }

    func borderEdges(style: ComputedStyle, percentBase: Double, fontSize: Double) -> EdgeSizes {
        func length(_ property: String) -> Double? {
            guard let value = style.value(property) else { return nil }
            return resolveLengthValue(value, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase))
        }
        let common = length("borderWidth") ?? 0
        return EdgeSizes(top: length("borderTopWidth") ?? common,
                         right: length("borderRightWidth") ?? common,
                         bottom: length("borderBottomWidth") ?? common,
                         left: length("borderLeftWidth") ?? common)
    }

    func intrinsicTextSize(_ text: String, style: ComputedStyle, parentFontSize: Double, widthLimit: Double? = nil) -> CGSize {
        let fontSize = self.fontSize(for: style, parentSize: parentFontSize)
        let font = fontFor(style: style, size: fontSize)
        let transformed = transformedText(text, style: style)
        let lineHeight = resolvedLineHeight(style: style, fontSize: fontSize, parentFontSize: parentFontSize)
        let lines = splitLines(transformed, style: style, font: font, widthLimit: widthLimit, letterSpacing: letterSpacing(style: style, fontSize: fontSize))
        var width = 0.0
        for line in lines { width = max(width, measureText(line, font: font, letterSpacing: letterSpacing(style: style, fontSize: fontSize)).width) }
        let spacing = style.length("lineSpacing", percentBase: lineHeight, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        let height = Double(lines.count) * lineHeight + max(0, Double(lines.count - 1)) * spacing
        return CGSize(width: width, height: max(lineHeight, height))
    }

    func measureNode(_ node: Node, parentStyle: ComputedStyle?, availableWidth: Double, availableHeight: Double) -> CGSize {
        switch node {
        case .text(let textNode):
            let style = parentStyle ?? ComputedStyle()
            let text = textNode.parts.compactMap { expr -> String? in
                if case .string(let value)? = expr.value { return value }
                return nil
            }.joined()
            return intrinsicTextSize(text, style: style, parentFontSize: parentStyle.map { self.fontSize(for: $0, parentSize: 16) } ?? 16)
        case .fragment(let fragment):
            var width = 0.0
            var height = 0.0
            for child in fragment.children {
                let size = measureNode(child, parentStyle: parentStyle, availableWidth: availableWidth, availableHeight: availableHeight)
                width = max(width, size.width)
                height += size.height
            }
            return CGSize(width: width, height: height)
        case .layer(_, _, let child):
            return measureNode(child, parentStyle: parentStyle, availableWidth: availableWidth, availableHeight: availableHeight)
        case .placeholder:
            return CGSize(width: 120, height: 32)
        case .unsupported:
            return CGSize(width: 120, height: 32)
        case .element(let element):
            let parentFont = parentStyle.map { self.fontSize(for: $0, parentSize: 16) } ?? 16
            let style = styleForNode(node, parent: parentStyle)
            if style.display == "none" { return .zero }
            let fontSize = self.fontSize(for: style, parentSize: parentFont)
            let padding = edgeSizes(prefix: "padding", style: style, percentBase: availableWidth, fontSize: fontSize, writingDirection: style.writingDirection)
            let border = borderEdges(style: style, percentBase: availableWidth, fontSize: fontSize)
            var content = CGSize(width: 0, height: 0)
            let children = element.children ?? []
            if !children.isEmpty {
                var sizes: [CGSize] = []
                for child in children { sizes.append(measureNode(child, parentStyle: style, availableWidth: availableWidth, availableHeight: availableHeight)) }
                let direction = style.keyword("direction", default: "column")
                if style.display == "flex" || style.display == "inline-flex" || direction == "row" {
                    content.width = sizes.reduce(0) { $0 + $1.width }
                    content.height = sizes.map(\.height).max() ?? 0
                } else if direction == "overlay" {
                    content.width = sizes.map(\.width).max() ?? 0
                    content.height = sizes.map(\.height).max() ?? 0
                } else {
                    content.width = sizes.map(\.width).max() ?? 0
                    content.height = sizes.reduce(0) { $0 + $1.height }
                }
            } else if let text = elementText(element) {
                content = intrinsicTextSize(text, style: style, parentFontSize: parentFont)
            }
            // Explicit width/height are part of intrinsic measurement for flex and grid items.
            // Without them rectangular leaf items measure as zero and are later compressed away.
            let measuredWidth = dimension("width", style: style, percentBase: availableWidth, intrinsic: content.width, available: availableWidth, padding: padding, border: border, fontSize: fontSize, forceFill: false)
            let measuredHeight = dimension("height", style: style, percentBase: availableHeight, intrinsic: content.height, available: availableHeight, padding: padding, border: border, fontSize: fontSize, forceFill: false, vertical: true)
            return CGSize(width: measuredWidth, height: measuredHeight)
        }
    }

    func layoutNode(_ node: Node, parentStyle: ComputedStyle?, x: Double, y: Double, availableWidth: Double, availableHeight: Double, forceFill: Bool = false) -> LayoutOutput? {
        switch node {
        case .fragment(let fragment):
            let style = parentStyle ?? ComputedStyle()
            let box = RenderBox(id: fragment.id, kind: "fragment", role: nil, style: style)
            box.frame = CGRect(x: x, y: y, width: availableWidth, height: availableHeight)
            var cursor = y
            for child in fragment.children {
                if let childBox = layoutNode(child, parentStyle: parentStyle, x: x, y: cursor, availableWidth: availableWidth, availableHeight: availableHeight)?.box {
                    box.children.append(childBox)
                    cursor = childBox.frame.maxY
                }
            }
            return LayoutOutput(box: box, intrinsic: box.frame.size)
        case .layer(let id, _, let child):
            let style = styleForNode(node, parent: parentStyle)
            let parentFont = parentStyle.map { self.fontSize(for: $0, parentSize: 16) } ?? 16
            let fontSize = self.fontSize(for: style, parentSize: parentFont)
            let padding = edgeSizes(prefix: "padding", style: style, percentBase: availableWidth, fontSize: fontSize, writingDirection: style.writingDirection)
            let border = borderEdges(style: style, percentBase: availableWidth, fontSize: fontSize)
            let intrinsic = measureNode(child, parentStyle: style, availableWidth: availableWidth, availableHeight: availableHeight)
            let width = dimension("width", style: style, percentBase: availableWidth, intrinsic: intrinsic.width, available: availableWidth, padding: padding, border: border, fontSize: fontSize, forceFill: forceFill)
            let box = RenderBox(id: id, kind: "layer", role: nil, style: style)
            box.padding = padding
            box.border = border
            box.frame = CGRect(x: x, y: y, width: width, height: 0)
            let contentWidth = max(0, width - padding.horizontal - border.horizontal)
            if let childOutput = layoutNode(child, parentStyle: style, x: box.frame.minX + border.left + padding.left, y: box.frame.minY + border.top + padding.top, availableWidth: contentWidth, availableHeight: availableHeight, forceFill: false) {
                box.children.append(childOutput.box!)
                let contentHeight = dimension("height", style: style, percentBase: availableHeight, intrinsic: childOutput.box!.frame.height, available: availableHeight, padding: padding, border: border, fontSize: fontSize, forceFill: false, vertical: true)
                box.frame.size.height = contentHeight
                if forceFill { box.frame.size.height = availableHeight }
            } else {
                box.frame.size.height = padding.vertical + border.vertical
            }
            return LayoutOutput(box: box, intrinsic: box.frame.size)
        case .text:
            // Text nodes are laid out by their element parent. A direct text child receives an anonymous block.
            guard let parentStyle else { return nil }
            let parentFont = self.fontSize(for: parentStyle, parentSize: 16)
            let textNode: TextNode
            if case .text(let node) = node { textNode = node } else { return nil }
            let text = textNode.parts.compactMap { expr -> String? in
                if case .string(let value)? = expr.value { return value }
                return nil
            }.joined()
            let size = intrinsicTextSize(text, style: parentStyle, parentFontSize: parentFont, widthLimit: availableWidth)
            let box = RenderBox(id: textNode.id, kind: "text", role: nil, style: parentStyle)
            box.frame = CGRect(x: x, y: y, width: availableWidth, height: size.height)
            layoutTextRuns(in: box, text: text, width: availableWidth, parentFontSize: parentFont)
            return LayoutOutput(box: box, intrinsic: box.frame.size)
        case .placeholder(let placeholder):
            let box = RenderBox(id: placeholder.id, kind: "placeholder", role: nil, style: parentStyle ?? ComputedStyle())
            box.frame = CGRect(x: x, y: y, width: min(160, availableWidth), height: 32)
            box.placeholder = placeholder.reason
            return LayoutOutput(box: box, intrinsic: box.frame.size)
        case .unsupported(let kind, let id):
            let box = RenderBox(id: id, kind: "placeholder", role: nil, style: parentStyle ?? ComputedStyle())
            box.frame = CGRect(x: x, y: y, width: min(160, availableWidth), height: 32)
            box.placeholder = "unsupported node \(kind)"
            return LayoutOutput(box: box, intrinsic: box.frame.size)
        case .element(let element):
            return layoutElement(element, parentStyle: parentStyle, x: x, y: y, availableWidth: availableWidth, availableHeight: availableHeight, forceFill: forceFill)
        }
    }

    func dimension(_ property: String, style: ComputedStyle, percentBase: Double, intrinsic: Double, available: Double, padding: EdgeSizes, border: EdgeSizes, fontSize: Double, forceFill: Bool, vertical: Bool = false) -> Double {
        let extras = vertical ? padding.vertical + border.vertical : padding.horizontal + border.horizontal
        var contentOrBorder: Double?
        var fill = forceFill
        if let raw = style.value(property) {
            if let length = resolveLengthValue(raw, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase)) {
                contentOrBorder = length
            } else if case .keyword(let keyword) = raw {
                switch keyword {
                case "fill": fill = true
                case "fit", "auto": break
                default: break
                }
            }
        }
        var result: Double
        if let specified = contentOrBorder {
            if style.keyword("boxSizing", default: "content-box") == "border-box" {
                result = max(0, specified)
            } else {
                result = max(0, specified + extras)
            }
        } else if fill {
            result = max(0, available)
        } else {
            result = max(0, intrinsic + extras)
        }
        let minProperty = vertical ? "minHeight" : "minWidth"
        let maxProperty = vertical ? "maxHeight" : "maxWidth"
        if let minValue = style.length(minProperty, percentBase: percentBase, environment: environment, fontSize: fontSize, emBase: fontSize) {
            let minimum = style.keyword("boxSizing", default: "content-box") == "border-box" ? minValue : minValue + extras
            result = max(result, minimum)
        }
        if let maxValue = style.length(maxProperty, percentBase: percentBase, environment: environment, fontSize: fontSize, emBase: fontSize) {
            let maximum = style.keyword("boxSizing", default: "content-box") == "border-box" ? maxValue : maxValue + extras
            result = min(result, maximum)
        }
        return max(0, result)
    }

    func layoutElement(_ element: Element, parentStyle: ComputedStyle?, x: Double, y: Double, availableWidth: Double, availableHeight: Double, forceFill: Bool) -> LayoutOutput? {
        let node = Node.element(element)
        let style = styleForNode(node, parent: parentStyle)
        if style.display == "none" { return nil }
        let parentFont = parentStyle.map { self.fontSize(for: $0, parentSize: 16) } ?? 16
        let fontSize = self.fontSize(for: style, parentSize: parentFont)
        let writingDirection = style.writingDirection
        let padding = edgeSizes(prefix: "padding", style: style, percentBase: availableWidth, fontSize: fontSize, writingDirection: writingDirection)
        let border = borderEdges(style: style, percentBase: availableWidth, fontSize: fontSize)
        let margin = marginEdges(style: style, percentBase: availableWidth, fontSize: fontSize, writingDirection: writingDirection, availableWidth: availableWidth)
        let intrinsicMeasure = measureNode(node, parentStyle: parentStyle, availableWidth: availableWidth, availableHeight: availableHeight)
        var width = dimension("width", style: style, percentBase: availableWidth, intrinsic: intrinsicMeasure.width, available: availableWidth - max(0, margin.left + margin.right), padding: padding, border: border, fontSize: fontSize, forceFill: forceFill)

        // Auto horizontal margins share leftover space in a block formatting context.
        var leftMargin = margin.left
        var rightMargin = margin.right
        if leftMargin == -Double.greatestFiniteMagnitude || rightMargin == -Double.greatestFiniteMagnitude {
            let fixedLeft = leftMargin == -Double.greatestFiniteMagnitude ? 0 : leftMargin
            let fixedRight = rightMargin == -Double.greatestFiniteMagnitude ? 0 : rightMargin
            let autoCount = (leftMargin == -Double.greatestFiniteMagnitude ? 1 : 0) + (rightMargin == -Double.greatestFiniteMagnitude ? 1 : 0)
            let share = max(0, availableWidth - width - fixedLeft - fixedRight) / Double(autoCount)
            if leftMargin == -Double.greatestFiniteMagnitude { leftMargin = share }
            if rightMargin == -Double.greatestFiniteMagnitude { rightMargin = share }
        }

        let box = RenderBox(id: element.id, kind: "element", role: element.role, style: style)
        box.margin = EdgeSizes(top: margin.top, right: rightMargin, bottom: margin.bottom, left: leftMargin)
        box.padding = padding
        box.border = border
        let elementX = x + leftMargin
        let elementY = y + margin.top
        box.frame = CGRect(x: elementX, y: elementY, width: width, height: 0)

        let contentWidth = max(0, width - padding.horizontal - border.horizontal)
        let contentX = box.frame.minX + border.left + padding.left
        let contentY = box.frame.minY + border.top + padding.top
        // Percent heights and vertical grid tracks need the containing block's height, not
        // the viewport-sized remaining height. Estimate the border box first; explicit heights
        // are exact, while intrinsic heights are refined after children are laid out.
        let estimatedHeight = dimension("height", style: style, percentBase: availableHeight, intrinsic: max(0, intrinsicMeasure.height - padding.vertical - border.vertical), available: availableHeight, padding: padding, border: border, fontSize: fontSize, forceFill: forceFill, vertical: true)
        let estimatedContentHeight = max(0, estimatedHeight - padding.vertical - border.vertical)
        let contentHeight = layoutChildren(of: element, into: box, x: contentX, y: contentY, width: contentWidth, heightLimit: estimatedContentHeight, fontSize: fontSize)
        let intrinsicHeight = max(intrinsicMeasure.height - padding.vertical - border.vertical, contentHeight)
        var height = dimension("height", style: style, percentBase: availableHeight, intrinsic: intrinsicHeight, available: availableHeight, padding: padding, border: border, fontSize: fontSize, forceFill: forceFill, vertical: true)
        if forceFill { height = availableHeight }
        box.frame.size.height = height

        // Relative offsets move the painted and laid-out box without changing the space already used by siblings.
        if style.keyword("position", default: "static") == "relative" {
            box.frame = box.frame.offsetBy(dx: offsetLength(style, propertyX: "left", propertyNegativeX: "right", percentBase: availableWidth, fontSize: fontSize), dy: offsetLength(style, propertyX: "top", propertyNegativeX: "bottom", percentBase: availableHeight, fontSize: fontSize))
        }
        return LayoutOutput(box: box, intrinsic: box.frame.size)
    }

    func offsetLength(_ style: ComputedStyle, propertyX: String, propertyNegativeX: String, percentBase: Double, fontSize: Double) -> Double {
        if let positive = style.length(propertyX, percentBase: percentBase, environment: environment, fontSize: fontSize, emBase: fontSize) { return positive }
        if let negative = style.length(propertyNegativeX, percentBase: percentBase, environment: environment, fontSize: fontSize, emBase: fontSize) { return -negative }
        return 0
    }

    func layoutChildren(of element: Element, into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double, fontSize: Double) -> Double {
        let children = element.children ?? []
        let text = elementText(element)
        if children.isEmpty, let text {
            return layoutTextRuns(in: box, text: text, width: width, parentFontSize: fontSize)
        }
        guard !children.isEmpty else { return 0 }

        let display = box.style.display
        if display == "flex" || display == "inline-flex" {
            return layoutFlexChildren(children, into: box, x: x, y: y, width: width, heightLimit: heightLimit)
        }
        if display == "grid" || display == "inline-grid" {
            return layoutGridChildren(children, into: box, x: x, y: y, width: width, heightLimit: heightLimit)
        }
        if display == "table" {
            return layoutTableChildren(children, into: box, x: x, y: y, width: width, heightLimit: heightLimit)
        }
        if display == "table-row" {
            return layoutTableRowChildren(children, into: box, x: x, y: y, width: width, heightLimit: heightLimit)
        }
        if display == "inline" || display == "inline-block" {
            return layoutInlineChildren(children, into: box, x: x, y: y, width: width, heightLimit: heightLimit)
        }
        if box.style.keyword("direction", default: "column") == "overlay" {
            var maxBottom = 0.0
            var normal: [RenderBox] = []
            for child in children {
                guard let output = layoutNode(child, parentStyle: box.style, x: x, y: y, availableWidth: width, availableHeight: heightLimit) else { continue }
                if let childBox = output.box {
                    normal.append(childBox)
                    maxBottom = max(maxBottom, childBox.frame.maxY - y)
                }
            }
            box.children = normal
            return maxBottom
        }

        var cursor = y
        var positioned: [RenderBox] = []
        let gap = box.style.length("rowGap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? box.style.length("gap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        var first = true
        for child in children {
            let positionStyle = styleForNode(child, parent: box.style)
            let position = positionStyle.keyword("position", default: "static")
            if position == "absolute" || position == "fixed" {
                if let placed = layoutPositioned(child, parentStyle: box.style, container: box, width: width, height: heightLimit, fixed: position == "fixed") {
                    positioned.append(placed)
                }
                continue
            }
            if !first { cursor += gap }
            first = false
            guard let output = layoutNode(child, parentStyle: box.style, x: x, y: cursor, availableWidth: width, availableHeight: heightLimit) else { continue }
            if let childBox = output.box {
                box.children.append(childBox)
                cursor = childBox.frame.maxY + childBox.margin.bottom
            }
        }
        box.children.append(contentsOf: positioned)
        return max(0, cursor - y)
    }

    func layoutPositioned(_ node: Node, parentStyle: ComputedStyle, container: RenderBox, width: Double, height: Double, fixed: Bool) -> RenderBox? {
        let style = styleForNode(node, parent: parentStyle)
        let fontSize = self.fontSize(for: style, parentSize: 16)
        let baseX = fixed ? 0 : container.frame.minX + container.border.left
        let baseY = fixed ? 0 : container.frame.minY + container.border.top
        let baseWidth = fixed ? environment.size.width : max(0, container.frame.width - container.border.horizontal)
        let baseHeight = fixed ? environment.size.height : max(0, container.frame.height - container.border.vertical)
        let left = style.length("left", percentBase: baseWidth, environment: environment, fontSize: fontSize, emBase: fontSize)
        let right = style.length("right", percentBase: baseWidth, environment: environment, fontSize: fontSize, emBase: fontSize)
        let top = style.length("top", percentBase: baseHeight, environment: environment, fontSize: fontSize, emBase: fontSize)
        let bottom = style.length("bottom", percentBase: baseHeight, environment: environment, fontSize: fontSize, emBase: fontSize)
        let intrinsic = measureNode(node, parentStyle: parentStyle, availableWidth: baseWidth, availableHeight: baseHeight)
        var x = baseX + (left ?? 0)
        if left == nil, let right { x = baseX + baseWidth - right - intrinsic.width }
        var y = baseY + (top ?? 0)
        if top == nil, let bottom { y = baseY + baseHeight - bottom - intrinsic.height }
        return layoutNode(node, parentStyle: parentStyle, x: x, y: y, availableWidth: baseWidth, availableHeight: baseHeight)?.box
    }

    func layoutFlexChildren(_ children: [Node], into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double) -> Double {
        let style = box.style
        let fontSize = self.fontSize(for: style, parentSize: 16)
        let direction = style.keyword("direction", default: "row")
        if direction == "overlay" {
            var extent = 0.0
            for child in children {
                guard let childBox = layoutNode(child, parentStyle: style, x: x, y: y, availableWidth: width, availableHeight: heightLimit)?.box else { continue }
                box.children.append(childBox)
                extent = max(extent, childBox.frame.maxY - y)
            }
            return extent
        }
        let horizontal = direction == "row"
        let mainAvailable = horizontal ? width : heightLimit
        let crossAvailable = horizontal ? heightLimit : width
        let rowGap = style.length("rowGap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? style.length("gap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        let columnGap = style.length("columnGap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? style.length("gap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        let mainGap = horizontal ? columnGap : rowGap
        let crossGap = horizontal ? rowGap : columnGap

        struct Item {
            var node: Node
            var style: ComputedStyle
            var order: Int
            var index: Int
            var basis: Double
            var cross: Double
            var grow: Double
            var shrink: Double
            var main: Double
        }
        var items: [Item] = []
        for (index, child) in children.enumerated() {
            let childStyle = styleForNode(child, parent: style)
            if childStyle.display == "none" { continue }
            let intrinsic = measureNode(child, parentStyle: style, availableWidth: width, availableHeight: heightLimit)
            let childFont = self.fontSize(for: childStyle, parentSize: fontSize)
            let mainIntrinsic = horizontal ? intrinsic.width : intrinsic.height
            let crossIntrinsic = horizontal ? intrinsic.height : intrinsic.width
            var basis = mainIntrinsic
            if let raw = childStyle.value("flexBasis") {
                if let length = resolveLengthValue(raw, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: childFont, emBase: childFont, percentBase: mainAvailable)) {
                    basis = length
                } else if case .keyword(let keyword) = raw, keyword == "max-content" || keyword == "min-content" || keyword == "content" || keyword == "fit-content" || keyword == "auto" {
                    basis = mainIntrinsic
                }
            } else if let explicit = childStyle.length(horizontal ? "width" : "height", percentBase: mainAvailable, environment: environment, fontSize: childFont, emBase: childFont) {
                basis = explicit
            }
            items.append(Item(node: child, style: childStyle, order: Int(childStyle.number("order", default: 0)), index: index, basis: basis, cross: crossIntrinsic, grow: childStyle.number("grow", default: 0), shrink: childStyle.number("shrink", default: 1), main: basis))
        }
        items.sort { ($0.order, $0.index) < ($1.order, $1.index) }
        let wrap = style.keyword("wrap", default: "nowrap") == "wrap"
        var lines: [[Item]] = []
        var current: [Item] = []
        var currentMain = 0.0
        for item in items {
            let added = (current.isEmpty ? 0 : mainGap) + item.basis
            if wrap && !current.isEmpty && currentMain + added > mainAvailable {
                lines.append(current)
                current = [item]
                currentMain = item.basis
            } else {
                current.append(item)
                currentMain += added
            }
        }
        if !current.isEmpty { lines.append(current) }

        let justify = style.keyword("justifyContent", default: "start")
        let align = style.keyword("alignItems", default: "stretch")
        var crossCursor = 0.0
        var maxMain = 0.0
        for line in lines {
            var mutable = line
            let bases = mutable.reduce(0) { $0 + $1.basis }
            let gaps = mainGap * Double(max(0, mutable.count - 1))
            let free = mainAvailable - bases - gaps
            let totalGrow = mutable.reduce(0) { $0 + $1.grow }
            if free > 0 && totalGrow > 0 {
                for index in mutable.indices { mutable[index].main = mutable[index].basis + free * mutable[index].grow / totalGrow }
            } else if free < 0 {
                let totalShrink = mutable.reduce(0) { $0 + $1.shrink * $1.basis }
                if totalShrink > 0 {
                    for index in mutable.indices { mutable[index].main = max(0, mutable[index].basis + free * mutable[index].shrink * mutable[index].basis / totalShrink) }
                }
            }
            let usedMain = mutable.reduce(0) { $0 + $1.main } + gaps
            maxMain = max(maxMain, usedMain)
            var leading = 0.0
            var gap = mainGap
            switch justify {
            case "center": leading = max(0, mainAvailable - usedMain) / 2
            case "end": leading = max(0, mainAvailable - usedMain)
            case "spaceBetween": gap = mutable.count > 1 ? mainGap + max(0, mainAvailable - usedMain) / Double(mutable.count - 1) : mainGap
            case "spaceAround": gap = mutable.isEmpty ? mainGap : mainGap + max(0, mainAvailable - usedMain) / Double(mutable.count); leading = mutable.isEmpty ? 0 : (gap - mainGap) / 2
            case "spaceEvenly": gap = mutable.isEmpty ? mainGap : mainGap + max(0, mainAvailable - usedMain) / Double(mutable.count + 1); leading = mutable.isEmpty ? 0 : gap - mainGap
            default: leading = 0
            }
            var mainCursor = leading
            let lineCross = mutable.map(\.cross).max() ?? 0
            for item in mutable {
                var crossPosition = 0.0
                var crossSize = item.cross
                switch align {
                case "center": crossPosition = max(0, lineCross - item.cross) / 2
                case "end": crossPosition = max(0, lineCross - item.cross)
                case "stretch": crossSize = max(item.cross, lineCross)
                case "baseline": crossPosition = max(0, lineCross - item.cross)
                default: crossPosition = 0
                }
                let childX = horizontal ? x + mainCursor : x + crossPosition
                let childY = horizontal ? y + crossCursor + crossPosition : y + mainCursor
                let childWidth = horizontal ? item.main : (align == "stretch" ? max(item.cross, min(crossAvailable, width)) : item.cross)
                let childHeight = horizontal ? (align == "stretch" ? max(item.cross, lineCross) : item.cross) : item.main
                if let childBox = layoutNode(item.node, parentStyle: style, x: childX, y: childY, availableWidth: horizontal ? childWidth : width, availableHeight: horizontal ? heightLimit : childHeight, forceFill: false)?.box {
                    // The measured/flexed size is authoritative for fixed rectangular items.
                    if horizontal {
                        childBox.frame.size.width = childWidth
                        if align == "stretch" { childBox.frame.size.height = childHeight }
                    } else {
                        childBox.frame.size.height = childHeight
                        if align == "stretch" { childBox.frame.size.width = childWidth }
                    }
                    box.children.append(childBox)
                }
                mainCursor += item.main + gap
            }
            crossCursor += lineCross + crossGap
        }
        if horizontal { return max(0, crossCursor - (lines.isEmpty ? 0 : crossGap)) }
        return maxMain
    }

    func trackBreadth(_ track: GridTrack, available: Double, content: Double, remainingFraction: Double?) -> Double {
        switch track {
        case .length(let length):
            return resolveLength(length, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: 16, emBase: 16, percentBase: available))
        case .fraction(let fr): return max(0, (remainingFraction ?? 0) * fr)
        case .keyword: return content
        case .minmax(let minTrack, let maxTrack):
            let lower = trackBreadth(minTrack, available: available, content: content, remainingFraction: nil)
            let upper = trackBreadth(maxTrack, available: available, content: content, remainingFraction: remainingFraction)
            return max(lower, upper)
        }
    }

    func layoutGridChildren(_ children: [Node], into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double) -> Double {
        let style = box.style
        let fontSize = self.fontSize(for: style, parentSize: 16)
        var columns: [GridTrack] = []
        var rows: [GridTrack] = []
        if case .tracks(let values)? = style.value("gridTemplateColumns") { columns = values }
        if case .tracks(let values)? = style.value("gridTemplateRows") { rows = values }
        if columns.isEmpty { columns = [.keyword("auto")] }
        if rows.isEmpty { rows = [.keyword("auto")] }
        let columnGap = style.length("columnGap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? style.length("gap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        let rowGap = style.length("rowGap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? style.length("gap", percentBase: width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0

        struct Placement {
            var node: Node
            var column: Int
            var row: Int
            var columnSpan: Int
            var rowSpan: Int
            var intrinsic: CGSize
        }
        var placements: [Placement] = []
        var autoRow = 1
        var autoColumn = 1
        for child in children {
            let childStyle = styleForNode(child, parent: style)
            if childStyle.display == "none" { continue }
            func positiveInt(_ property: String) -> Int? {
                guard case .number(let value)? = childStyle.value(property), value >= 1 else { return nil }
                return Int(value.rounded())
            }
            let column = positiveInt("gridColumnStart") ?? autoColumn
            let row = positiveInt("gridRowStart") ?? autoRow
            let columnSpan = max(1, positiveInt("gridColumnSpan") ?? 1)
            let rowSpan = max(1, positiveInt("gridRowSpan") ?? 1)
            let intrinsic = measureNode(child, parentStyle: style, availableWidth: width, availableHeight: heightLimit)
            placements.append(Placement(node: child, column: column, row: row, columnSpan: columnSpan, rowSpan: rowSpan, intrinsic: intrinsic))
            autoColumn = column + columnSpan
            if autoColumn > columns.count {
                autoColumn = 1
                autoRow = row + rowSpan
            }
        }
        let columnCount = max(columns.count, placements.map { $0.column + $0.columnSpan - 1 }.max() ?? 1)
        let rowCount = max(rows.count, placements.map { $0.row + $0.rowSpan - 1 }.max() ?? 1)
        while columns.count < columnCount { columns.append(.keyword("auto")) }
        while rows.count < rowCount { rows.append(.keyword("auto")) }

        func contentPerTrack(_ index: Int, vertical: Bool) -> Double {
            placements.filter { vertical ? $0.row == index + 1 : $0.column == index + 1 }.map { vertical ? $0.intrinsic.height : $0.intrinsic.width }.max() ?? 0
        }
        func fixedSum(_ tracks: [GridTrack], available: Double, vertical: Bool) -> Double {
            tracks.enumerated().reduce(0) { partial, pair in
                if case .fraction = pair.element { return partial }
                return partial + trackBreadth(pair.element, available: available, content: contentPerTrack(pair.offset, vertical: vertical), remainingFraction: nil)
            }
        }
        let columnFractionTotal = columns.reduce(0) { partial, track in
            if case .fraction(let fr) = track { return partial + fr }
            if case .minmax(_, let maxTrack) = track, case .fraction(let fr) = maxTrack { return partial + fr }
            return partial
        }
        let rowFractionTotal = rows.reduce(0) { partial, track in
            if case .fraction(let fr) = track { return partial + fr }
            if case .minmax(_, let maxTrack) = track, case .fraction(let fr) = maxTrack { return partial + fr }
            return partial
        }
        let remainingColumns = max(0, width - fixedSum(columns, available: width, vertical: false) - columnGap * Double(columnCount - 1))
        let remainingRows = max(0, heightLimit - fixedSum(rows, available: heightLimit, vertical: true) - rowGap * Double(rowCount - 1))
        let columnWidths = columns.enumerated().map { pair -> Double in
            let unit = columnFractionTotal > 0 ? remainingColumns / columnFractionTotal : 0
            return trackBreadth(pair.element, available: width, content: contentPerTrack(pair.offset, vertical: false), remainingFraction: unit)
        }
        let rowHeights = rows.enumerated().map { pair -> Double in
            let unit = rowFractionTotal > 0 ? remainingRows / rowFractionTotal : 0
            return trackBreadth(pair.element, available: heightLimit, content: contentPerTrack(pair.offset, vertical: true), remainingFraction: unit)
        }
        var columnPositions = [x]
        for index in 0..<columnCount { columnPositions.append(columnPositions.last! + columnWidths[index] + columnGap) }
        var rowPositions = [y]
        for index in 0..<rowCount { rowPositions.append(rowPositions.last! + rowHeights[index] + rowGap) }
        for placement in placements {
            let px = columnPositions[placement.column - 1]
            let py = rowPositions[placement.row - 1]
            let endColumn = min(columnCount, placement.column + placement.columnSpan - 1)
            let endRow = min(rowCount, placement.row + placement.rowSpan - 1)
            let pw = columnPositions[endColumn] - columnGap - px
            let ph = rowPositions[endRow] - rowGap - py
            if let childBox = layoutNode(placement.node, parentStyle: style, x: px, y: py, availableWidth: pw, availableHeight: ph, forceFill: true)?.box {
                childBox.frame.size = CGSize(width: pw, height: ph)
                box.children.append(childBox)
            }
        }
        return rowPositions.last! - rowGap - y
    }

    func layoutTableChildren(_ children: [Node], into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double) -> Double {
        // A table is rows top to bottom. Each row distributes width equally unless a cell declares width.
        var cursor = y
        var rowWidths: [Double] = []
        let rows = children.filter { child in
            styleForNode(child, parent: box.style).display == "table-row"
        }
        let columnCount = rows.map { row -> Int in
            if case .element(let element) = row { return (element.children ?? []).count }
            return 0
        }.max() ?? 1
        for column in 0..<max(1, columnCount) {
            var widest = 0.0
            for row in rows {
                if case .element(let element) = row, column < (element.children ?? []).count {
                    widest = max(widest, measureNode((element.children ?? [])[column], parentStyle: box.style, availableWidth: width, availableHeight: heightLimit).width)
                }
            }
            rowWidths.append(widest)
        }
        let totalIntrinsic = rowWidths.reduce(0, +)
        if totalIntrinsic < width {
            rowWidths = rowWidths.map { $0 + (width - totalIntrinsic) / Double(rowWidths.count) }
        }
        for row in rows {
            guard case .element(let rowElement) = row else { continue }
            var cx = x
            var rowHeight = 0.0
            let cells = rowElement.children ?? []
            for (column, cell) in cells.enumerated() {
                let cellWidth = rowWidths[min(column, rowWidths.count - 1)]
                if let cellBox = layoutNode(cell, parentStyle: box.style, x: cx, y: cursor, availableWidth: cellWidth, availableHeight: heightLimit, forceFill: true)?.box {
                    cellBox.frame.size.width = cellWidth
                    box.children.append(cellBox)
                    rowHeight = max(rowHeight, cellBox.frame.height)
                }
                cx += cellWidth
            }
            cursor += rowHeight
        }
        return cursor - y
    }

    func layoutTableRowChildren(_ children: [Node], into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double) -> Double {
        let cellWidth = width / Double(max(1, children.count))
        var cursor = x
        var height = 0.0
        for child in children {
            if let childBox = layoutNode(child, parentStyle: box.style, x: cursor, y: y, availableWidth: cellWidth, availableHeight: heightLimit, forceFill: true)?.box {
                childBox.frame.size.width = cellWidth
                box.children.append(childBox)
                height = max(height, childBox.frame.height)
            }
            cursor += cellWidth
        }
        return height
    }

    func layoutInlineChildren(_ children: [Node], into box: RenderBox, x: Double, y: Double, width: Double, heightLimit: Double) -> Double {
        var cursor = x
        var height = 0.0
        var lineStart = y
        for child in children {
            let intrinsic = measureNode(child, parentStyle: box.style, availableWidth: width, availableHeight: heightLimit)
            if cursor > x && cursor + intrinsic.width > x + width {
                cursor = x
                lineStart += height
                height = 0
            }
            if let childBox = layoutNode(child, parentStyle: box.style, x: cursor, y: lineStart, availableWidth: intrinsic.width, availableHeight: heightLimit)?.box {
                childBox.frame.size.width = max(childBox.frame.width, intrinsic.width)
                box.children.append(childBox)
                height = max(height, childBox.frame.height)
                cursor += childBox.frame.width
            }
        }
        return lineStart + height - y
    }

    func elementText(_ element: Element) -> String? {
        guard let children = element.children, !children.isEmpty else { return nil }
        var result = ""
        var onlyText = true
        for child in children {
            if case .text(let text) = child {
                for part in text.parts {
                    if case .string(let value)? = part.value { result += value }
                }
            } else { onlyText = false }
        }
        return onlyText && !result.isEmpty ? result : nil
    }
}

extension ComputedStyle {
    func replacing(_ property: String, with value: StyleValue) -> ComputedStyle {
        var copy = self
        copy.storage[property] = value
        copy.unresolved.remove(property)
        return copy
    }
}
