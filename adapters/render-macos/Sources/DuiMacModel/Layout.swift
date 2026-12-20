import AppKit
import Foundation

public struct RenderEnvironment {
    public var viewportWidth: Double
    public var viewportHeight: Double
    public var fontScale: Double
    public var colorScheme: String
    /// True only when the host had to use the unproven light fallback.
    public var colorSchemeUnproven: Bool
    public var interaction: String?
    public var motionTimeMs: Double

    public init(
        viewportWidth: Double,
        viewportHeight: Double,
        fontScale: Double = 1,
        colorScheme: String = "light",
        colorSchemeUnproven: Bool = false,
        interaction: String? = nil,
        motionTimeMs: Double = 0
    ) {
        self.viewportWidth = viewportWidth
        self.viewportHeight = viewportHeight
        self.fontScale = fontScale
        self.colorScheme = colorScheme
        self.colorSchemeUnproven = colorSchemeUnproven
        self.interaction = interaction
        self.motionTimeMs = motionTimeMs
    }
}

struct EdgeSizes {
    var top = 0.0
    var right = 0.0
    var bottom = 0.0
    var left = 0.0

    var horizontal: Double { left + right }
    var vertical: Double { top + bottom }
}

struct ComputedStyle {
    var values: [String: StyleValue] = [:]
    var unresolvedProperties: [String] = []
}

final class LayoutBox {
    let id: String
    let nodeKind: String
    var role: String?
    var style: ComputedStyle
    var children: [LayoutBox] = []
    var frame: CGRect
    var margin = EdgeSizes()
    var padding = EdgeSizes()
    var border = EdgeSizes()
    var text: String?
    var textLines: [PositionedTextLine] = []
    var textIntrinsicWidth = 0.0
    var contentHeight = 0.0
    var opacity = 1.0

    init(id: String, nodeKind: String, role: String? = nil, style: ComputedStyle, frame: CGRect) {
        self.id = id
        self.nodeKind = nodeKind
        self.role = role
        self.style = style
        self.frame = frame
    }

    var outerWidth: Double { frame.width + margin.horizontal }
    var outerHeight: Double { frame.height + margin.vertical }

    func shift(dx: Double, dy: Double) {
        frame.origin.x += dx
        frame.origin.y += dy
        for child in children {
            child.shift(dx: dx, dy: dy)
        }
    }
}

public enum SceneBuildError: Error, CustomStringConvertible {
    case noComponent

    public var description: String {
        switch self {
        case .noComponent: "model has no component"
        }
    }
}

public final class ModelSceneBuilder {
    private var environment = RenderEnvironment(viewportWidth: 0, viewportHeight: 0)
    private var motionOverrides: [String: [String: StyleValue]] = [:]

    public init() {}

    public func scene(for model: SourceModel, environment: RenderEnvironment) throws -> RenderScene {
        self.environment = environment
        self.motionOverrides = computeMotionOverrides(model: model)
        guard let component = model.components.first else { throw SceneBuildError.noComponent }
        let empty = ComputedStyle()
        guard let root = layoutNode(
            component.root,
            x: 0,
            y: 0,
            availableWidth: environment.viewportWidth,
            availableHeight: environment.viewportHeight,
            parent: empty,
            isRoot: true
        ) else {
            throw SceneBuildError.noComponent
        }
        var primitives: [ScenePrimitive] = []
        emit(root, parentTransform: .identity, clip: nil, primitives: &primitives)
        return RenderScene(
            width: environment.viewportWidth,
            height: environment.viewportHeight,
            background: RGBAColor(red: 1, green: 1, blue: 1),
            primitives: primitives
        )
    }

    // MARK: Style computation

    private static let naturallyInherited: Set<String> = [
        "color", "fontFamily", "fontSize", "fontWeight", "fontStyle", "lineHeight", "letterSpacing",
        "textAlign", "textDecorationLine", "textTransform", "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk", "whiteSpace", "writingDirection", "fontOpticalSize", "lineSpacing",
    ]

    private func computedStyle(_ declarations: [StyleDeclaration], parent: ComputedStyle, nodeId: String) -> ComputedStyle {
        var result = ComputedStyle()
        for property in Self.naturallyInherited {
            if let value = parent.values[property] {
                result.values[property] = value
            }
        }
        for declaration in declarations {
            if let condition = declaration.when, !conditionHolds(condition) {
                continue
            }
            var value = declaration.value
            if case .token(_, let resolved) = value {
                if let resolved {
                    value = resolved
                } else {
                    value = .unresolved(text: "token", reason: "unresolved-token", refinement: nil)
                }
            }
            if case .keyword(let keyword) = value, keyword == "inherit" {
                if let inherited = parent.values[declaration.property] {
                    result.values[declaration.property] = inherited
                } else {
                    result.values.removeValue(forKey: declaration.property)
                }
                continue
            }
            if case .unresolved = value {
                if !result.unresolvedProperties.contains(declaration.property) {
                    result.unresolvedProperties.append(declaration.property)
                }
            }
            result.values[declaration.property] = value
        }
        if let overrides = motionOverrides[nodeId] {
            for (property, value) in overrides {
                result.values[property] = value
            }
        }
        return result
    }

    private func conditionHolds(_ condition: Condition) -> Bool {
        if let minWidth = condition.minWidth,
           resolve(minWidth, property: "minWidth", axis: .width, fontSize: 16, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) > environment.viewportWidth {
            return false
        }
        if let maxWidth = condition.maxWidth,
           resolve(maxWidth, property: "maxWidth", axis: .width, fontSize: 16, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) < environment.viewportWidth {
            return false
        }
        if let interaction = condition.interaction, interaction != environment.interaction {
            return false
        }
        if let scheme = condition.colorScheme, scheme != environment.colorScheme {
            return false
        }
        if let expr = condition.expr {
            guard let value = evaluate(expr) else { return false }
            if value.truthy != true { return false }
            if let equals = condition.equals, value != equals { return false }
        }
        return true
    }

    private func evaluate(_ expr: Expr) -> JSONValue? {
        switch expr {
        case .literal(let value): return value
        case .viewportMatches(let minWidth, let maxWidth):
            if let minWidth,
               resolve(minWidth, property: "minWidth", axis: .width, fontSize: 16, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) > environment.viewportWidth {
                return .bool(false)
            }
            if let maxWidth,
               resolve(maxWidth, property: "maxWidth", axis: .width, fontSize: 16, containerWidth: environment.viewportWidth, containerHeight: environment.viewportHeight) < environment.viewportWidth {
                return .bool(false)
            }
            return .bool(true)
        case .unary(let operatorName, let value):
            guard let evaluated = evaluate(value) else { return nil }
            if operatorName == "!" { return .bool(!evaluated.truthy) }
            return nil
        case .binary(let operatorName, let left, let right):
            guard let l = evaluate(left), let r = evaluate(right) else { return nil }
            switch operatorName {
            case "===": return .bool(l == r)
            case "!==": return .bool(l != r)
            case "&&": return .bool(l.truthy && r.truthy)
            case "||": return .bool(l.truthy || r.truthy)
            case "+":
                if case .string(let ls) = l, case .string(let rs) = r { return .string(ls + rs) }
                if case .number(let ln) = l, case .number(let rn) = r { return .number(ln + rn) }
                return nil
            case ">", ">=", "<", "<=":
                guard case .number(let ln) = l, case .number(let rn) = r else { return nil }
                switch operatorName {
                case ">": return .bool(ln > rn)
                case ">=": return .bool(ln >= rn)
                case "<": return .bool(ln < rn)
                default: return .bool(ln <= rn)
                }
            default: return nil
            }
        case .conditional(let condition, let consequent, let alternate):
            guard let value = evaluate(condition) else { return nil }
            return evaluate(value.truthy ? consequent : alternate)
        case .undefined: return .null
        case .opaque: return nil
        }
    }

    // MARK: Motion

    private func computeMotionOverrides(model: SourceModel) -> [String: [String: StyleValue]] {
        var result: [String: [String: StyleValue]] = [:]
        for motion in model.motion {
            var active = true
            if motion.trigger.kind == "state", let condition = motion.trigger.condition {
                active = conditionHolds(condition)
            }
            guard active else { continue }
            let duration = max(motion.durationMs, 0)
            let delay = motion.delayMs ?? 0
            guard environment.motionTimeMs >= delay else { continue }
            let rawTime = duration == 0 ? 1 : min(1, max(0, (environment.motionTimeMs - delay) / duration))
            let eased = applyEasing(rawTime, easing: motion.easing)
            guard let value = interpolate(motion.from, motion.to, progress: eased) else { continue }
            result[motion.target, default: [:]][motion.property] = value
        }
        return result
    }

    private func applyEasing(_ x: Double, easing: MotionEasing) -> Double {
        switch easing.kind {
        case "linear": return x
        case "ease": return cubicBezier(x, 0.25, 0.1, 0.25, 1)
        case "ease-in": return cubicBezier(x, 0.42, 0, 1, 1)
        case "ease-out": return cubicBezier(x, 0, 0, 0.58, 1)
        case "ease-in-out": return cubicBezier(x, 0.42, 0, 0.58, 1)
        case "cubicBezier":
            let p = easing.points ?? [0, 0, 1, 1]
            return cubicBezier(x, p[0], p[1], p[2], p[3])
        default: return x
        }
    }

    private func cubicBezier(_ x: Double, _ x1: Double, _ y1: Double, _ x2: Double, _ y2: Double) -> Double {
        func sample(_ a1: Double, _ a2: Double, _ t: Double) -> Double {
            let inv = 1 - t
            return 3 * inv * inv * t * a1 + 3 * inv * t * t * a2 + t * t * t
        }
        var lo = 0.0
        var hi = 1.0
        var t = x
        for _ in 0..<24 {
            let estimate = sample(x1, x2, t)
            if estimate < x { lo = t } else { hi = t }
            t = (lo + hi) / 2
        }
        return sample(y1, y2, t)
    }

    private func interpolate(_ from: StyleValue, _ to: StyleValue, progress: Double) -> StyleValue? {
        switch (from, to) {
        case (.number(let a), .number(let b)):
            return .number(a + (b - a) * progress)
        case (.length(let a), .length(let b)):
            guard a.unit == b.unit else { return progress < 1 ? from : to }
            return .length(Length(value: a.value + (b.value - a.value) * progress, unit: a.unit))
        case (.color(let a), .color(let b)):
            guard let ca = RGBAColor(hex: a), let cb = RGBAColor(hex: b) else { return nil }
            func channel(_ x: Double, _ y: Double) -> Double { x + (y - x) * progress }
            let r = Int((channel(ca.red, cb.red) * 255).rounded())
            let g = Int((channel(ca.green, cb.green) * 255).rounded())
            let bl = Int((channel(ca.blue, cb.blue) * 255).rounded())
            let al = Int((channel(ca.alpha, cb.alpha) * 255).rounded())
            return .color(String(format: "#%02x%02x%02x%02x", r, g, bl, al))
        default:
            return progress < 1 ? from : to
        }
    }

    // MARK: Lengths and scalar style access

    enum Axis {
        case width
        case height
        case font
        case other
    }

    func resolve(
        _ length: Length,
        property: String,
        axis: Axis,
        fontSize: Double,
        containerWidth: Double,
        containerHeight: Double
    ) -> Double {
        let value = length.value
        switch length.unit {
        case "px", "pt", "dp": return value
        case "sp": return value * environment.fontScale
        case "rem": return value * 16
        case "em": return value * fontSize
        case "percent":
            switch axis {
            case .width: return value * containerWidth / 100
            case .height: return value * containerHeight / 100
            case .font: return value * fontSize / 100
            case .other: return value * containerWidth / 100
            }
        case "vw", "svw", "lvw", "dvw": return value * environment.viewportWidth / 100
        case "vh", "svh", "lvh", "dvh": return value * environment.viewportHeight / 100
        case "vmin": return value * min(environment.viewportWidth, environment.viewportHeight) / 100
        case "vmax": return value * max(environment.viewportWidth, environment.viewportHeight) / 100
        default: return value
        }
    }

    func resolveStyleLength(
        _ value: StyleValue?,
        property: String,
        axis: Axis,
        fontSize: Double,
        containerWidth: Double,
        containerHeight: Double
    ) -> Double? {
        guard let value else { return nil }
        switch value {
        case .length(let length):
            return resolve(length, property: property, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
        case .clamp(let minLength, let preferred, let maxLength):
            let lo = resolve(minLength, property: property, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            let mid = resolve(preferred, property: property, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            let hi = resolve(maxLength, property: property, axis: axis, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight)
            return min(max(mid, lo), hi)
        default:
            return nil
        }
    }

    func keyword(_ style: ComputedStyle, _ property: String, default fallback: String) -> String {
        if case .keyword(let value) = style.values[property] { return value }
        return fallback
    }

    func number(_ style: ComputedStyle, _ property: String, default fallback: Double) -> Double {
        if case .number(let value) = style.values[property] { return value }
        return fallback
    }

    func color(_ style: ComputedStyle, _ property: String) -> RGBAColor? {
        if case .color(let value) = style.values[property] { return RGBAColor(hex: value) }
        return nil
    }

    // MARK: Layout

    private func layoutNode(
        _ node: ModelNode,
        x: Double,
        y: Double,
        availableWidth: Double,
        availableHeight: Double,
        parent: ComputedStyle,
        isRoot: Bool = false
    ) -> LayoutBox? {
        switch node {
        case .element(let element):
            return layoutBoxNode(
                id: element.id,
                nodeKind: "element",
                role: element.role,
                declarations: element.style,
                children: element.children,
                x: x,
                y: y,
                availableWidth: availableWidth,
                availableHeight: availableHeight,
                parent: parent,
                isRoot: isRoot
            )
        case .layer(let layer):
            guard let child = layer.children.first else { return nil }
            return layoutBoxNode(
                id: layer.id,
                nodeKind: "layer",
                role: nil,
                declarations: layer.style,
                children: [child],
                x: x,
                y: y,
                availableWidth: availableWidth,
                availableHeight: availableHeight,
                parent: parent,
                isRoot: isRoot
            )
        case .fragment(let fragment):
            let style = computedStyle([], parent: parent, nodeId: fragment.id)
            let box = LayoutBox(id: fragment.id, nodeKind: "fragment", style: style, frame: CGRect(x: x, y: y, width: availableWidth, height: 0))
            var cursor = 0.0
            for child in fragment.children {
                if let childBox = layoutNode(child, x: x, y: y + cursor, availableWidth: availableWidth, availableHeight: availableHeight, parent: style) {
                    box.children.append(childBox)
                    cursor += childBox.outerHeight
                }
            }
            box.frame.size.height = cursor
            box.contentHeight = cursor
            return box
        case .text(let textNode):
            let text = textNode.parts.compactMap { part -> String? in
                guard case .literal(let value) = part, case .string(let string) = value else { return nil }
                return string
            }.joined()
            let box = LayoutBox(
                id: textNode.id,
                nodeKind: "text",
                style: computedStyle([], parent: parent, nodeId: textNode.id),
                frame: CGRect(x: x, y: y, width: 0, height: 0)
            )
            box.text = text
            layoutTextLeaf(box, availableWidth: availableWidth)
            return box
        case .placeholder(let placeholder):
            let style = computedStyle([], parent: parent, nodeId: placeholder.id)
            let box = LayoutBox(id: placeholder.id, nodeKind: "placeholder", style: style, frame: CGRect(x: x, y: y, width: min(180, availableWidth), height: 24))
            box.text = placeholder.reason
            return box
        case .unsupported(let unsupported):
            let style = computedStyle([], parent: parent, nodeId: unsupported.id)
            let box = LayoutBox(id: unsupported.id, nodeKind: "unsupported", style: style, frame: CGRect(x: x, y: y, width: min(180, availableWidth), height: 24))
            box.text = "unsupported \(unsupported.nodeKind)"
            return box
        }
    }

    private func layoutBoxNode(
        id: String,
        nodeKind: String,
        role: String?,
        declarations: [StyleDeclaration],
        children: [ModelNode],
        x: Double,
        y: Double,
        availableWidth: Double,
        availableHeight: Double,
        parent: ComputedStyle,
        isRoot: Bool
    ) -> LayoutBox {
        let style = computedStyle(declarations, parent: parent, nodeId: id)
        let fontSize = fontSize(for: style, parent: parent, containerWidth: availableWidth, containerHeight: availableHeight)
        let writingDirection = keyword(style, "writingDirection", default: keyword(parent, "writingDirection", default: "ltr"))

        func logical(_ startProperty: String, _ endProperty: String, axis: Axis) -> (start: Double, end: Double) {
            let start = resolveStyleLength(style.values[startProperty], property: startProperty, axis: axis, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
            let end = resolveStyleLength(style.values[endProperty], property: endProperty, axis: axis, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
            return writingDirection == "rtl" ? (end, start) : (start, end)
        }

        var padding = EdgeSizes()
        padding.top = resolveStyleLength(style.values["paddingTop"], property: "paddingTop", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        padding.bottom = resolveStyleLength(style.values["paddingBottom"], property: "paddingBottom", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        let paddingInline = logical("paddingStart", "paddingEnd", axis: .width)
        padding.left = paddingInline.start
        padding.right = paddingInline.end

        var margin = EdgeSizes()
        margin.top = resolveStyleLength(style.values["marginTop"], property: "marginTop", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        margin.bottom = resolveStyleLength(style.values["marginBottom"], property: "marginBottom", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        let marginInline = logical("marginStart", "marginEnd", axis: .width)
        margin.left = marginInline.start
        margin.right = marginInline.end

        var border = EdgeSizes()
        border.top = resolveStyleLength(style.values["borderTopWidth"], property: "borderTopWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
            ?? resolveStyleLength(style.values["borderWidth"], property: "borderWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        border.right = resolveStyleLength(style.values["borderRightWidth"], property: "borderRightWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
            ?? resolveStyleLength(style.values["borderWidth"], property: "borderWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        border.bottom = resolveStyleLength(style.values["borderBottomWidth"], property: "borderBottomWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
            ?? resolveStyleLength(style.values["borderWidth"], property: "borderWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
        border.left = resolveStyleLength(style.values["borderLeftWidth"], property: "borderLeftWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
            ?? resolveStyleLength(style.values["borderWidth"], property: "borderWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0

        let boxSizing = keyword(style, "boxSizing", default: "content-box")
        let widthAxis: Axis = .width
        let heightAxis: Axis = .height
        let specifiedWidth = resolveStyleLength(style.values["width"], property: "width", axis: widthAxis, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let specifiedHeight = resolveStyleLength(style.values["height"], property: "height", axis: heightAxis, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let intrinsicWidth = measureIntrinsicWidth(children, parent: style, availableWidth: availableWidth, availableHeight: availableHeight)
        let intrinsicHeight = measureIntrinsicHeight(children, parent: style, availableWidth: availableWidth, availableHeight: availableHeight)

        var outerWidth: Double?
        if let specifiedWidth {
            if boxSizing == "border-box" {
                outerWidth = specifiedWidth
            } else {
                outerWidth = specifiedWidth + padding.horizontal + border.horizontal
            }
        } else if case .keyword(let widthKeyword) = style.values["width"] {
            switch widthKeyword {
            case "fill": outerWidth = max(0, availableWidth - margin.horizontal)
            case "fit", "auto": outerWidth = intrinsicWidth + padding.horizontal + border.horizontal
            default: break
            }
        }
        if outerWidth == nil {
            outerWidth = isRoot ? availableWidth : min(max(intrinsicWidth + padding.horizontal + border.horizontal, 0), max(availableWidth, 0))
        }

        func applyWidthLimit(_ property: String, limit: Double, isMin: Bool) {
            guard let outer = outerWidth else { return }
            if boxSizing == "border-box" {
                outerWidth = isMin ? max(outer, limit) : min(outer, limit)
            } else {
                let adjusted = limit + padding.horizontal + border.horizontal
                outerWidth = isMin ? max(outer, adjusted) : min(outer, adjusted)
            }
        }
        if let minWidth = resolveStyleLength(style.values["minWidth"], property: "minWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
            applyWidthLimit("minWidth", limit: minWidth, isMin: true)
        }
        if let maxWidth = resolveStyleLength(style.values["maxWidth"], property: "maxWidth", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
            applyWidthLimit("maxWidth", limit: maxWidth, isMin: false)
        }

        var outerHeight: Double?
        if let specifiedHeight {
            outerHeight = boxSizing == "border-box" ? specifiedHeight : specifiedHeight + padding.vertical + border.vertical
        } else if case .keyword(let heightKeyword) = style.values["height"] {
            switch heightKeyword {
            case "fill": outerHeight = max(0, availableHeight - margin.vertical)
            case "fit", "auto": outerHeight = intrinsicHeight + padding.vertical + border.vertical
            default: break
            }
        }

        if let minHeight = resolveStyleLength(style.values["minHeight"], property: "minHeight", axis: .height, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
            let adjusted = boxSizing == "border-box" ? minHeight : minHeight + padding.vertical + border.vertical
            outerHeight = max(outerHeight ?? 0, adjusted)
        }
        if let maxHeight = resolveStyleLength(style.values["maxHeight"], property: "maxHeight", axis: .height, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
            let adjusted = boxSizing == "border-box" ? maxHeight : maxHeight + padding.vertical + border.vertical
            if let existing = outerHeight {
                outerHeight = min(existing, adjusted)
            }
        }

        if case .keyword(let auto) = style.values["marginStart"], auto == "auto", let outer = outerWidth {
            if writingDirection == "ltr" { margin.left = max(0, (availableWidth - outer) / 2) } else { margin.right = max(0, (availableWidth - outer) / 2) }
        }
        if case .keyword(let auto) = style.values["marginEnd"], auto == "auto", let outer = outerWidth {
            if writingDirection == "ltr" { margin.right = max(0, (availableWidth - outer) / 2) } else { margin.left = max(0, (availableWidth - outer) / 2) }
        }
        let initialHeight = outerHeight ?? 0
        let box = LayoutBox(id: id, nodeKind: nodeKind, role: role, style: style, frame: CGRect(x: x, y: y, width: outerWidth ?? 0, height: initialHeight))
        box.margin = margin
        box.padding = padding
        box.border = border
        box.opacity = number(style, "opacity", default: 1)

        let contentX = x + border.left + padding.left
        let contentY = y + border.top + padding.top
        let contentWidth = max(0, (outerWidth ?? 0) - border.horizontal - padding.horizontal)
        let contentHeightLimit = outerHeight.map { max(0, $0 - border.vertical - padding.vertical) }
        let usedHeight = layoutChildren(
            box,
            modelChildren: children,
            x: contentX,
            y: contentY,
            width: contentWidth,
            height: contentHeightLimit ?? availableHeight,
            parentStyle: style
        )
        if outerHeight == nil {
            box.frame.size.height = usedHeight + padding.vertical + border.vertical
        }
        box.contentHeight = usedHeight

        // Relative and sticky positioning are paint-layout offsets after normal placement.
        let left = resolveStyleLength(style.values["left"], property: "left", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let right = resolveStyleLength(style.values["right"], property: "right", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let top = resolveStyleLength(style.values["top"], property: "top", axis: .height, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let bottom = resolveStyleLength(style.values["bottom"], property: "bottom", axis: .height, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight)
        let position = keyword(style, "position", default: "static")
        if position == "relative" || position == "sticky" {
            var dx = 0.0
            var dy = 0.0
            if let left { dx += left }
            if let right { dx -= right }
            if let top { dy += top }
            if let bottom { dy -= bottom }
            if dx != 0 || dy != 0 { box.shift(dx: dx, dy: dy) }
        }
        return box
    }

    private func layoutTextLeaf(_ box: LayoutBox, availableWidth: Double) {
        let style = box.style
        let font = fontSpec(for: style, containerWidth: availableWidth, containerHeight: environment.viewportHeight)
        let lineHeight = textLineHeight(for: style, fontSize: font.size, containerWidth: availableWidth)
        let lineSpacing = resolveStyleLength(style.values["lineSpacing"], property: "lineSpacing", axis: .font, fontSize: font.size, containerWidth: availableWidth, containerHeight: environment.viewportHeight) ?? 0
        let letterSpacing = resolveStyleLength(style.values["letterSpacing"], property: "letterSpacing", axis: .font, fontSize: font.size, containerWidth: availableWidth, containerHeight: environment.viewportHeight) ?? 0
        let result = TextEngine.layout(
            text: box.text ?? "",
            font: font,
            maxWidth: availableWidth.isFinite ? availableWidth : nil,
            whiteSpace: keyword(style, "whiteSpace", default: "normal"),
            lineHeight: lineHeight,
            lineSpacing: lineSpacing,
            textAlign: keyword(style, "textAlign", default: "start"),
            letterSpacing: letterSpacing,
            textTransform: keyword(style, "textTransform", default: "none"),
            writingDirection: keyword(style, "writingDirection", default: "ltr")
        )
        box.textLines = result.lines
        box.textIntrinsicWidth = result.intrinsicWidth
        box.frame.size.width = min(max(availableWidth, 0), max(result.intrinsicWidth, 0))
        if availableWidth.isFinite, availableWidth > 0 {
            box.frame.size.width = availableWidth
        }
        box.frame.size.height = result.height
        box.contentHeight = result.height
    }

    private func layoutChildren(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        guard !modelChildren.isEmpty else { return 0 }
        let display = keyword(box.style, "display", default: "block")
        if display == "none" { return 0 }
        if display == "flex" || display == "inline-flex" {
            return layoutFlex(box, modelChildren: modelChildren, x: x, y: y, width: width, height: height, parentStyle: parentStyle)
        }
        if display == "grid" || display == "inline-grid" {
            return layoutGrid(box, modelChildren: modelChildren, x: x, y: y, width: width, height: height, parentStyle: parentStyle)
        }
        if display == "table" {
            return layoutTable(box, modelChildren: modelChildren, x: x, y: y, width: width, parentStyle: parentStyle)
        }
        if display == "inline" || display == "inline-block" || keyword(box.style, "direction", default: "") == "row" {
            return layoutInline(box, modelChildren: modelChildren, x: x, y: y, width: width, height: height, parentStyle: parentStyle)
        }
        return layoutBlock(box, modelChildren: modelChildren, x: x, y: y, width: width, height: height, parentStyle: parentStyle)
    }

    private func layoutBlock(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        let fontSize = fontSize(for: box.style, parent: parentStyle, containerWidth: width, containerHeight: height)
        let rowGap = resolveStyleLength(box.style.values["rowGap"], property: "rowGap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height)
            ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0
        var cursor = 0.0
        var absoluteChildren: [LayoutBox] = []
        for child in modelChildren {
            guard let childBox = layoutNode(child, x: x, y: y + cursor, availableWidth: width, availableHeight: height, parent: box.style) else { continue }
            let position = keyword(childBox.style, "position", default: "static")
            if position == "absolute" || position == "fixed" {
                absoluteChildren.append(childBox)
            } else {
                childBox.shift(dx: childBox.margin.left, dy: childBox.margin.top)
                cursor += childBox.margin.top + childBox.frame.height + childBox.margin.bottom + rowGap
                box.children.append(childBox)
            }
        }
        for childBox in absoluteChildren {
            placeOutOfFlow(childBox, in: box, x: x, y: y, width: width, height: height)
            box.children.append(childBox)
        }
        return max(0, cursor - (cursor > 0 ? rowGap : 0))
    }

    private func layoutInline(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        let fontSize = fontSize(for: box.style, parent: parentStyle, containerWidth: width, containerHeight: height)
        let columnGap = resolveStyleLength(box.style.values["columnGap"], property: "columnGap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height)
            ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0
        var cursorX = 0.0
        var lineHeight = 0.0
        for child in modelChildren {
            guard let childBox = layoutNode(child, x: x + cursorX, y: y, availableWidth: max(0, width - cursorX), availableHeight: height, parent: box.style) else { continue }
            childBox.shift(dx: childBox.margin.left, dy: childBox.margin.top)
            cursorX += childBox.margin.left + childBox.frame.width + childBox.margin.right + columnGap
            lineHeight = max(lineHeight, childBox.margin.top + childBox.frame.height + childBox.margin.bottom)
            box.children.append(childBox)
        }
        return lineHeight
    }

    private func layoutFlex(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        let direction = keyword(box.style, "direction", default: "row")
        if direction == "overlay" {
            var maxHeight = 0.0
            var maxWidth = 0.0
            for child in modelChildren {
                guard let childBox = layoutNode(child, x: x, y: y, availableWidth: width, availableHeight: height, parent: box.style) else { continue }
                box.children.append(childBox)
                maxHeight = max(maxHeight, childBox.outerHeight)
                maxWidth = max(maxWidth, childBox.outerWidth)
            }
            _ = maxWidth
            return maxHeight
        }

        let horizontal = direction != "column" && direction != "column-reverse"
        let reversed = direction == "row-reverse" || direction == "column-reverse"
        let fontSize = fontSize(for: box.style, parent: parentStyle, containerWidth: width, containerHeight: height)
        let mainGap = horizontal
            ? (resolveStyleLength(box.style.values["columnGap"], property: "columnGap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height)
                ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0)
            : (resolveStyleLength(box.style.values["rowGap"], property: "rowGap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height)
                ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0)
        let crossGap = horizontal
            ? (resolveStyleLength(box.style.values["rowGap"], property: "rowGap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0)
            : (resolveStyleLength(box.style.values["columnGap"], property: "columnGap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0)

        var items: [(box: LayoutBox, order: Int, index: Int)] = []
        for (index, child) in modelChildren.enumerated() {
            guard let childBox = layoutNode(child, x: 0, y: 0, availableWidth: width, availableHeight: height, parent: box.style) else { continue }
            let order = Int(number(childBox.style, "order", default: 0))
            items.append((childBox, order, index))
        }
        items.sort { lhs, rhs in
            if lhs.order == rhs.order { return lhs.index < rhs.index }
            return lhs.order < rhs.order
        }
        if reversed {
            items.reverse()
        }
        let containerMain = horizontal ? width : height
        let marginsMain: (LayoutBox) -> Double = { horizontal ? $0.margin.horizontal : $0.margin.vertical }
        let sizeMain: (LayoutBox) -> Double = { horizontal ? $0.frame.width : $0.frame.height }
        let sizeCross: (LayoutBox) -> Double = { horizontal ? $0.frame.height : $0.frame.width }
        let gapTotal = mainGap * Double(max(0, items.count - 1))
        var usedMain = items.reduce(0) { $0 + sizeMain($1.box) + marginsMain($1.box) } + gapTotal
        var free = containerMain - usedMain
        let growTotal = items.reduce(0) { $0 + max(0, number($1.box.style, "grow", default: 0)) }
        if free > 0, growTotal > 0 {
            for item in items {
                let extra = free * max(0, number(item.box.style, "grow", default: 0)) / growTotal
                if horizontal { item.box.frame.size.width += extra } else { item.box.frame.size.height += extra }
            }
        } else if free < 0 {
            let shrinkTotal = items.reduce(0) { $0 + max(0, number($1.box.style, "shrink", default: 1)) * sizeMain($1.box) }
            if shrinkTotal > 0 {
                for item in items {
                    let factor = max(0, number(item.box.style, "shrink", default: 1)) * sizeMain(item.box) / shrinkTotal
                    let reduction = min(sizeMain(item.box), -free * factor)
                    if horizontal { item.box.frame.size.width -= reduction } else { item.box.frame.size.height -= reduction }
                }
            }
        }
        usedMain = items.reduce(0) { $0 + sizeMain($1.box) + marginsMain($1.box) } + gapTotal
        free = containerMain - usedMain

        let justify = keyword(box.style, "justifyContent", default: "start")
        let physicalJustify: String
        if reversed {
            switch justify {
            case "start": physicalJustify = "end"
            case "end": physicalJustify = "start"
            default: physicalJustify = justify
            }
        } else {
            physicalJustify = justify
        }
        var mainCursor = 0.0
        var gap = mainGap
        switch physicalJustify {
        case "center": mainCursor = free / 2
        case "end": mainCursor = free
        case "spaceBetween": gap += items.count > 1 ? free / Double(items.count - 1) : 0
        case "spaceAround":
            gap += items.count > 0 ? free / Double(items.count) : 0
            mainCursor = gap / 2
        case "spaceEvenly":
            gap += free / Double(items.count + 1)
            mainCursor = gap
        default: break
        }

        let align = keyword(box.style, "alignItems", default: "stretch")
        var maxCross = 0.0
        for item in items {
            let childBox = item.box
            let mainMarginStart = horizontal ? childBox.margin.left : childBox.margin.top
            let crossSize = sizeCross(childBox) + (horizontal ? childBox.margin.vertical : childBox.margin.horizontal)
            maxCross = max(maxCross, crossSize)
            var crossPosition = horizontal ? childBox.margin.top : childBox.margin.left
            let containerCross = horizontal ? height : width
            switch align {
            case "center": crossPosition = max(0, (containerCross - sizeCross(childBox)) / 2)
            case "end": crossPosition = max(0, containerCross - sizeCross(childBox) - (horizontal ? childBox.margin.bottom : childBox.margin.right))
            case "stretch":
                if horizontal, childBox.frame.height == 0 {
                    childBox.frame.size.height = max(0, containerCross - childBox.margin.vertical)
                } else if !horizontal, childBox.frame.width == 0 {
                    childBox.frame.size.width = max(0, containerCross - childBox.margin.horizontal)
                }
            default: break
            }
            let px = horizontal ? x + mainCursor + mainMarginStart : x + crossPosition
            let py = horizontal ? y + crossPosition : y + mainCursor + mainMarginStart
            childBox.shift(dx: px - childBox.frame.minX, dy: py - childBox.frame.minY)
            mainCursor += sizeMain(childBox) + marginsMain(childBox) + gap
            box.children.append(childBox)
        }
        _ = crossGap
        return horizontal ? maxCross : usedMain
    }

    private func layoutGrid(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        height: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        let fontSize = fontSize(for: box.style, parent: parentStyle, containerWidth: width, containerHeight: height)
        let columnGap = resolveStyleLength(box.style.values["columnGap"], property: "columnGap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height)
            ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0
        let rowGap = resolveStyleLength(box.style.values["rowGap"], property: "rowGap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height)
            ?? resolveStyleLength(box.style.values["gap"], property: "gap", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 0

        var columnTracks = tracks(from: box.style.values["gridTemplateColumns"])
        if columnTracks.isEmpty {
            let minimum = resolveStyleLength(box.style.values["gridColumnMinimum"], property: "gridColumnMinimum", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height) ?? 120
            let count = max(1, Int((width + columnGap) / max(1, minimum + columnGap)))
            columnTracks = Array(repeating: GridTrack.fraction(1), count: count)
        }
        var rowTracks = tracks(from: box.style.values["gridTemplateRows"])

        var childBoxes: [LayoutBox] = []
        for child in modelChildren {
            guard let childBox = layoutNode(child, x: 0, y: 0, availableWidth: width, availableHeight: height, parent: box.style) else { continue }
            childBoxes.append(childBox)
        }

        let columnCount = columnTracks.count
        if rowTracks.isEmpty {
            let rows = max(1, Int(ceil(Double(childBoxes.count) / Double(max(1, columnCount)))))
            rowTracks = Array(repeating: GridTrack.keyword("auto"), count: rows)
        }

        var placements: [(child: LayoutBox, column: Int, row: Int, columnSpan: Int, rowSpan: Int)] = []
        var occupancy: Set<String> = []
        var cursorRow = 0
        var cursorColumn = 0
        for child in childBoxes {
            let columnSpan = max(1, Int(number(child.style, "gridColumnSpan", default: 1)))
            let rowSpan = max(1, Int(number(child.style, "gridRowSpan", default: 1)))
            var column = Int(number(child.style, "gridColumnStart", default: 0)) - 1
            var row = Int(number(child.style, "gridRowStart", default: 0)) - 1
            if column < 0 || row < 0 {
                var found = false
                while !found {
                    if cursorColumn + columnSpan > columnCount {
                        cursorColumn = 0
                        cursorRow += 1
                    }
                    var collision = false
                    for rr in cursorRow..<(cursorRow + rowSpan) {
                        for cc in cursorColumn..<(cursorColumn + columnSpan) {
                            if occupancy.contains("\(rr):\(cc)") { collision = true }
                        }
                    }
                    if !collision {
                        column = cursorColumn
                        row = cursorRow
                        found = true
                    } else {
                        cursorColumn += 1
                    }
                }
            }
            for rr in row..<(row + rowSpan) {
                for cc in column..<(column + columnSpan) {
                    occupancy.insert("\(rr):\(cc)")
                }
            }
            placements.append((child, column, row, columnSpan, rowSpan))
            cursorColumn = column + columnSpan
            cursorRow = row
        }

        let rowCount = max(rowTracks.count, (placements.map { $0.row + $0.rowSpan }.max() ?? 1))
        while rowTracks.count < rowCount { rowTracks.append(.keyword("auto")) }
        let columnSizes = solveTracks(columnTracks, available: width, gap: columnGap, boxes: childBoxes, horizontal: true)
        let rowSizes = solveTracks(rowTracks, available: height, gap: rowGap, boxes: childBoxes, horizontal: false)

        var columnOffsets: [Double] = [0]
        for (index, size) in columnSizes.enumerated() {
            columnOffsets.append(columnOffsets[index] + size + columnGap)
        }
        var rowOffsets: [Double] = [0]
        for (index, size) in rowSizes.enumerated() {
            rowOffsets.append(rowOffsets[index] + size + rowGap)
        }

        var usedHeight = 0.0
        for placement in placements {
            let child = placement.child
            let columnEnd = min(columnSizes.count, placement.column + placement.columnSpan)
            let rowEnd = min(rowSizes.count, placement.row + placement.rowSpan)
            guard placement.column < columnOffsets.count, placement.row < rowOffsets.count else { continue }
            let cellX = x + columnOffsets[placement.column]
            let cellY = y + rowOffsets[placement.row]
            let cellWidth = columnOffsets[min(columnEnd, columnOffsets.count - 1)] - columnGap - columnOffsets[placement.column]
            let cellHeight = rowOffsets[min(rowEnd, rowOffsets.count - 1)] - rowGap - rowOffsets[placement.row]
            child.shift(dx: cellX + child.margin.left - child.frame.minX, dy: cellY + child.margin.top - child.frame.minY)
            if child.frame.width == 0 || keyword(child.style, "width", default: "") == "fill" {
                child.frame.size.width = max(0, cellWidth - child.margin.horizontal)
            }
            if child.frame.height == 0 || keyword(child.style, "height", default: "") == "fill" {
                child.frame.size.height = max(0, cellHeight - child.margin.vertical)
            }
            box.children.append(child)
            usedHeight = max(usedHeight, cellY - y + cellHeight)
        }
        return usedHeight
    }

    private func layoutTable(
        _ box: LayoutBox,
        modelChildren: [ModelNode],
        x: Double,
        y: Double,
        width: Double,
        parentStyle: ComputedStyle
    ) -> Double {
        var cursorY = 0.0
        for child in modelChildren {
            guard let rowBox = layoutNode(child, x: x, y: y + cursorY, availableWidth: width, availableHeight: environment.viewportHeight, parent: box.style) else { continue }
            // A table row lays out its cell children evenly when they are boxes.
            if !rowBox.children.isEmpty {
                let count = rowBox.children.count
                let cellWidth = width / Double(max(1, count))
                var rowHeight = 0.0
                for (index, cell) in rowBox.children.enumerated() {
                    cell.shift(dx: x + cellWidth * Double(index) - cell.frame.minX, dy: y + cursorY - cell.frame.minY)
                    if cell.frame.width == 0 { cell.frame.size.width = cellWidth }
                    rowHeight = max(rowHeight, cell.frame.height)
                }
                rowBox.frame.size.height = rowHeight
                cursorY += rowHeight
            } else {
                cursorY += rowBox.frame.height
            }
            box.children.append(rowBox)
        }
        return cursorY
    }

    private func placeOutOfFlow(_ child: LayoutBox, in parent: LayoutBox, x: Double, y: Double, width: Double, height: Double) {
        let fontSize = fontSize(for: child.style, parent: parent.style, containerWidth: width, containerHeight: height)
        let left = resolveStyleLength(child.style.values["left"], property: "left", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height)
        let right = resolveStyleLength(child.style.values["right"], property: "right", axis: .width, fontSize: fontSize, containerWidth: width, containerHeight: height)
        let top = resolveStyleLength(child.style.values["top"], property: "top", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height)
        let bottom = resolveStyleLength(child.style.values["bottom"], property: "bottom", axis: .height, fontSize: fontSize, containerWidth: width, containerHeight: height)
        var px = x
        var py = y
        if let left { px = x + left + child.margin.left }
        if let right { px = x + width - right - child.frame.width - child.margin.right }
        if let top { py = y + top + child.margin.top }
        if let bottom { py = y + height - bottom - child.frame.height - child.margin.bottom }
        child.shift(dx: px - child.frame.minX, dy: py - child.frame.minY)
    }

    private func tracks(from value: StyleValue?) -> [GridTrack] {
        guard case .tracks(let tracks) = value else { return [] }
        return tracks
    }

    private func solveTracks(_ tracks: [GridTrack], available: Double, gap: Double, boxes: [LayoutBox], horizontal: Bool) -> [Double] {
        var sizes = Array(repeating: 0.0, count: tracks.count)
        var fractions: [(index: Int, fr: Double)] = []
        for (index, track) in tracks.enumerated() {
            switch track {
            case .length(let length):
                sizes[index] = resolve(length, property: horizontal ? "gridTemplateColumns" : "gridTemplateRows", axis: horizontal ? .width : .height, fontSize: 16, containerWidth: available, containerHeight: environment.viewportHeight)
            case .fraction(let fr):
                fractions.append((index, fr))
            case .keyword(let keyword):
                let intrinsic = boxes.map { horizontal ? $0.outerWidth : $0.outerHeight }.max() ?? 24
                sizes[index] = keyword == "min-content" ? min(intrinsic, max(24, available / Double(max(1, tracks.count)))) : intrinsic
            case .minmax(let minTrack, let maxTrack):
                let minimum = trackSize(minTrack, available: available, fallback: 0, horizontal: horizontal)
                let maximum = trackSize(maxTrack, available: available, fallback: available, horizontal: horizontal)
                sizes[index] = max(minimum, min(maximum, available / Double(max(1, tracks.count))))
            }
        }
        let fixed = sizes.reduce(0, +) + gap * Double(max(0, tracks.count - 1))
        let remaining = max(0, available - fixed)
        let totalFr = fractions.reduce(0) { $0 + $1.fr }
        if totalFr > 0 {
            for fraction in fractions {
                sizes[fraction.index] = remaining * fraction.fr / totalFr
            }
        }
        return sizes
    }

    private func trackSize(_ track: GridTrack, available: Double, fallback: Double, horizontal: Bool) -> Double {
        switch track {
        case .length(let length):
            return resolve(length, property: horizontal ? "gridTemplateColumns" : "gridTemplateRows", axis: horizontal ? .width : .height, fontSize: 16, containerWidth: available, containerHeight: environment.viewportHeight)
        case .fraction(let fr): return available * fr
        case .keyword: return fallback
        case .minmax(_, let max): return trackSize(max, available: available, fallback: fallback, horizontal: horizontal)
        }
    }

    // MARK: Intrinsic measurement and typography

    private func measureIntrinsicWidth(_ children: [ModelNode], parent: ComputedStyle, availableWidth: Double, availableHeight: Double) -> Double {
        var maximum = 0.0
        var horizontalSum = 0.0
        let display = keyword(parent, "display", default: "block")
        let direction = keyword(parent, "direction", default: "column")
        for child in children {
            let width = intrinsicWidth(of: child, parent: parent, availableWidth: availableWidth, availableHeight: availableHeight)
            maximum = max(maximum, width)
            horizontalSum += width
        }
        if display == "flex" || display == "inline-flex" || direction == "row" || direction == "row-reverse" || display == "inline" || display == "inline-block" {
            return horizontalSum
        }
        return maximum
    }

    private func measureIntrinsicHeight(_ children: [ModelNode], parent: ComputedStyle, availableWidth: Double, availableHeight: Double) -> Double {
        var maximum = 0.0
        var verticalSum = 0.0
        let display = keyword(parent, "display", default: "block")
        let direction = keyword(parent, "direction", default: "column")
        for child in children {
            let height = intrinsicHeight(of: child, parent: parent, availableWidth: availableWidth, availableHeight: availableHeight)
            maximum = max(maximum, height)
            verticalSum += height
        }
        if display == "flex" || direction == "row" || direction == "row-reverse" || display == "inline" || display == "inline-block" {
            return maximum
        }
        return verticalSum
    }

    private func intrinsicWidth(of node: ModelNode, parent: ComputedStyle, availableWidth: Double, availableHeight: Double) -> Double {
        switch node {
        case .text(let textNode):
            let text = textNode.parts.compactMap { part -> String? in
                guard case .literal(let value) = part, case .string(let string) = value else { return nil }
                return string
            }.joined()
            let font = fontSpec(for: parent, containerWidth: availableWidth, containerHeight: availableHeight)
            let letterSpacing = resolveStyleLength(parent.values["letterSpacing"], property: "letterSpacing", axis: .font, fontSize: font.size, containerWidth: availableWidth, containerHeight: availableHeight) ?? 0
            return TextEngine.measure(text, font: font, letterSpacing: letterSpacing).width
        case .element(let element):
            let style = computedStyle(element.style, parent: parent, nodeId: element.id)
            let fontSize = fontSize(for: style, parent: parent, containerWidth: availableWidth, containerHeight: availableHeight)
            if let width = resolveStyleLength(style.values["width"], property: "width", axis: .width, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
                return width
            }
            let child = measureIntrinsicWidth(element.children, parent: style, availableWidth: availableWidth, availableHeight: availableHeight)
            return child
        case .layer(let layer):
            let style = computedStyle(layer.style, parent: parent, nodeId: layer.id)
            let child = layer.children.first.map { intrinsicWidth(of: $0, parent: style, availableWidth: availableWidth, availableHeight: availableHeight) } ?? 0
            return child
        case .fragment(let fragment):
            return measureIntrinsicWidth(fragment.children, parent: parent, availableWidth: availableWidth, availableHeight: availableHeight)
        case .placeholder:
            return 180
        case .unsupported:
            return 180
        }
    }

    private func intrinsicHeight(of node: ModelNode, parent: ComputedStyle, availableWidth: Double, availableHeight: Double) -> Double {
        switch node {
        case .text(let textNode):
            let text = textNode.parts.compactMap { part -> String? in
                guard case .literal(let value) = part, case .string(let string) = value else { return nil }
                return string
            }.joined()
            let font = fontSpec(for: parent, containerWidth: availableWidth, containerHeight: availableHeight)
            let lineHeight = textLineHeight(for: parent, fontSize: font.size, containerWidth: availableWidth)
            let lines = max(1, text.components(separatedBy: "\n").count)
            return Double(lines) * lineHeight
        case .element(let element):
            let style = computedStyle(element.style, parent: parent, nodeId: element.id)
            let fontSize = fontSize(for: style, parent: parent, containerWidth: availableWidth, containerHeight: availableHeight)
            if let height = resolveStyleLength(style.values["height"], property: "height", axis: .height, fontSize: fontSize, containerWidth: availableWidth, containerHeight: availableHeight) {
                return height
            }
            return measureIntrinsicHeight(element.children, parent: style, availableWidth: availableWidth, availableHeight: availableHeight)
        case .layer(let layer):
            let style = computedStyle(layer.style, parent: parent, nodeId: layer.id)
            return layer.children.first.map { intrinsicHeight(of: $0, parent: style, availableWidth: availableWidth, availableHeight: availableHeight) } ?? 0
        case .fragment(let fragment):
            return measureIntrinsicHeight(fragment.children, parent: parent, availableWidth: availableWidth, availableHeight: availableHeight)
        case .placeholder, .unsupported:
            return 24
        }
    }

    func fontSize(for style: ComputedStyle, parent: ComputedStyle, containerWidth: Double, containerHeight: Double) -> Double {
        let parentSize: Double
        if case .length(let parentLength) = parent.values["fontSize"] {
            parentSize = resolve(parentLength, property: "fontSize", axis: .font, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight)
        } else {
            parentSize = 16
        }
        return resolveStyleLength(style.values["fontSize"], property: "fontSize", axis: .font, fontSize: parentSize, containerWidth: containerWidth, containerHeight: containerHeight) ?? parentSize
    }

    func fontSpec(for style: ComputedStyle, containerWidth: Double, containerHeight: Double) -> FontSpec {
        let fontSize = resolveStyleLength(style.values["fontSize"], property: "fontSize", axis: .font, fontSize: 16, containerWidth: containerWidth, containerHeight: containerHeight) ?? 16
        var families: [String] = []
        if case .keyword(let list) = style.values["fontFamily"] {
            families = list.split(separator: ",").map { String($0).trimmingCharacters(in: .whitespaces) }
        }
        var optical: Double? = nil
        if case .keyword(let auto) = style.values["fontOpticalSize"], auto == "auto" {
            optical = fontSize
        } else if let explicit = resolveStyleLength(style.values["fontOpticalSize"], property: "fontOpticalSize", axis: .font, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight) {
            optical = explicit
        }
        return FontSpec(
            families: families,
            size: fontSize,
            weight: number(style, "fontWeight", default: 400),
            italic: keyword(style, "fontStyle", default: "normal") == "italic",
            opticalSize: optical
        )
    }

    func textLineHeight(for style: ComputedStyle, fontSize: Double, containerWidth: Double) -> Double {
        if case .number(let multiplier) = style.values["lineHeight"] {
            return fontSize * multiplier
        }
        if let explicit = resolveStyleLength(style.values["lineHeight"], property: "lineHeight", axis: .font, fontSize: fontSize, containerWidth: containerWidth, containerHeight: environment.viewportHeight) {
            return explicit
        }
        return fontSize * 1.2
    }
}

/// Renderer host scheme selection: explicit caller value, then the expanded model's
/// proven document scheme, then light explicitly marked as unproven.
public func resolvedDocumentColorScheme(model: SourceModel, explicit: String?) -> (scheme: String, unproven: Bool) {
    if explicit == "light" || explicit == "dark" { return (explicit!, false) }
    if let proven = model.documentStyle?.colorScheme, proven == "light" || proven == "dark" { return (proven, false) }
    return ("light", true)
}
