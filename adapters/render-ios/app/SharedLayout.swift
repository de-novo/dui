import CoreText
import Foundation
import SwiftUI
import UIKit

private let iosSharedControlTags: Set<String> = ["button", "input", "meter", "progress", "select", "textarea"]
private let iosSharedControlBoxProperties: Set<String> = [
    "background", "backgroundColor", "fillLayers", "borderColor", "borderStyle", "borderWidth",
    "borderTopColor", "borderTopStyle", "borderTopWidth", "borderRightColor", "borderRightStyle",
    "borderRightWidth", "borderBottomColor", "borderBottomStyle", "borderBottomWidth",
    "borderLeftColor", "borderLeftStyle", "borderLeftWidth", "borderRadius", "borderTopLeftRadius",
    "borderTopRightRadius", "borderBottomLeftRadius", "borderBottomRightRadius", "boxShadow",
]
private let iosSharedControlTextProperties: Set<String> = [
    "color", "fontFamily", "fontSize", "fontStyle", "fontWeight", "letterSpacing", "lineHeight",
    "textAlign", "textDecorationLine", "textTransform", "whiteSpace",
]
private let iosSharedNativeAppearances: [String: Set<String>] = [
    "button": ["push-button", "square-button"],
    "input": ["textfield", "searchfield", "checkbox", "radio", "range"],
    "meter": ["meter"],
    "progress": ["progress-bar"],
    "select": ["menulist", "menulist-button"],
    "textarea": ["textfield"],
]

private struct IOSSharedStyleContext {
    var styles: [String: SwiftUIResolvedStyle] = [:]
    var nodes: [String: ModelNode] = [:]
    var elementNodes: [String: ElementNode] = [:]
}

private func iosSharedLiteralString(_ expr: Expr?) -> String? {
    guard case .literal(.string(let value))? = expr else { return nil }
    return value
}

private func iosSharedExprText(_ expr: Expr) -> String? {
    switch expr {
    case .literal(.string(let value)): return value
    case .literal(.number(let value)):
        return value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value)
    case .literal(.bool(let value)): return value ? "true" : "false"
    default: return nil
    }
}

private func iosSharedSubtreeText(_ node: ModelNode) -> String {
    switch node {
    case .text(let text):
        return text.parts.compactMap(iosSharedExprText).joined()
    case .element(let element):
        return element.children.map(iosSharedSubtreeText).joined()
    case .layer(let layer):
        return layer.children.map(iosSharedSubtreeText).joined()
    case .fragment(let fragment):
        return fragment.children.map(iosSharedSubtreeText).joined()
    case .placeholder, .unsupported:
        return ""
    }
}

private func iosSharedSelectOptions(_ nodes: [ModelNode]) -> [ElementNode] {
    var options: [ElementNode] = []
    for node in nodes {
        switch node {
        case .element(let element) where element.tag.lowercased() == "option":
            options.append(element)
        case .element(let element) where element.tag.lowercased() == "optgroup":
            options.append(contentsOf: iosSharedSelectOptions(element.children))
        case .fragment(let fragment):
            options.append(contentsOf: iosSharedSelectOptions(fragment.children))
        case .layer(let layer):
            options.append(contentsOf: iosSharedSelectOptions(layer.children))
        default:
            break
        }
    }
    return options
}

private func iosSharedSelectedPropPresent(_ expr: Expr?) -> Bool {
    guard let expr else { return false }
    if case .literal(.bool(false)) = expr { return false }
    if case .literal(.null) = expr { return false }
    if case .undefined = expr { return false }
    return true
}

private func iosSharedSelectDisplayText(_ element: ElementNode) -> String {
    let options = iosSharedSelectOptions(element.children)
    guard !options.isEmpty else { return "" }
    func optionValue(_ option: ElementNode) -> String {
        iosSharedExprTextOrNil(option.props["value"]) ?? iosSharedSubtreeText(.element(option))
    }
    if let value = iosSharedExprTextOrNil(element.props["value"]),
       let option = options.first(where: { optionValue($0) == value }) {
        return iosSharedSubtreeText(.element(option))
    }
    if let option = options.first(where: { iosSharedSelectedPropPresent($0.props["selected"]) }) {
        return iosSharedSubtreeText(.element(option))
    }
    return iosSharedSubtreeText(.element(options[0]))
}

private func iosSharedControlDisplayText(_ element: ElementNode) -> String {
    switch element.tag.lowercased() {
    case "select":
        return iosSharedSelectDisplayText(element)
    case "input":
        return iosSharedExprTextOrNil(element.props["value"]) ?? iosSharedExprTextOrNil(element.props["placeholder"]) ?? ""
    case "textarea":
        return iosSharedExprTextOrNil(element.props["value"]) ?? iosSharedExprTextOrNil(element.props["placeholder"]) ?? iosSharedSubtreeText(.element(element))
    default:
        return iosSharedSubtreeText(.element(element))
    }
}

private func iosSharedExprTextOrNil(_ expr: Expr?) -> String? {
    guard let expr else { return nil }
    return iosSharedExprText(expr)
}

private func iosSharedControlAppearance(_ element: ElementNode, style: SwiftUIResolvedStyle, environment: RenderEnvironment, resolver: SwiftUIStyleResolver) -> String {
    let tag = element.tag.lowercased()
    guard iosSharedControlTags.contains(tag) else { return "css" }
    if tag == "input", iosSharedLiteralString(element.props["type"])?.lowercased() == "hidden" { return "css" }
    var authorStyled = false
    for declaration in element.style where iosSharedControlBoxProperties.contains(declaration.property) {
        guard declaration.when == nil || resolver.conditionHolds(declaration.when!) else { continue }
        if declaration.from?.syntax != "userAgent" { authorStyled = true }
    }
    if style.keyword("appearance", default: "") == "none" || authorStyled { return "css" }
    let appearance = style.keyword("appearance", default: "")
    if appearance == "auto" || iosSharedNativeAppearances[tag]?.contains(appearance) == true { return "native" }
    return "css"
}

private func iosSharedScalar(_ style: SwiftUIResolvedStyle, _ property: String, axis: SwiftUILengthAxis, fontSize: Double, width: Double, height: Double, resolver: SwiftUIStyleResolver) -> Double? {
    resolver.scalar(style.values[property], axis: axis, fontSize: fontSize, containerWidth: width, containerHeight: height)
}

private func iosSharedColor(_ style: SwiftUIResolvedStyle, _ property: String) -> UIColor? {
    style.color(property)?.uiColor
}

private func iosSharedRoundedPath(_ rect: CGRect, radii: CornerRadii) -> UIBezierPath {
    if radii.topLeft == radii.topRight, radii.topRight == radii.bottomRight, radii.bottomRight == radii.bottomLeft {
        if radii.topLeft == 0 { return UIBezierPath(rect: rect) }
        return UIBezierPath(roundedRect: rect, cornerRadius: radii.topLeft)
    }
    let path = UIBezierPath()
    let k = 0.5522847498
    let tl = radii.topLeft
    let tr = radii.topRight
    let br = radii.bottomRight
    let bl = radii.bottomLeft
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.addLine(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    if tr > 0 {
        path.addCurve(to: CGPoint(x: rect.maxX, y: rect.minY + tr), controlPoint1: CGPoint(x: rect.maxX - tr + tr * k, y: rect.minY), controlPoint2: CGPoint(x: rect.maxX, y: rect.minY + tr - tr * k))
    }
    path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    if br > 0 {
        path.addCurve(to: CGPoint(x: rect.maxX - br, y: rect.maxY), controlPoint1: CGPoint(x: rect.maxX, y: rect.maxY - br + br * k), controlPoint2: CGPoint(x: rect.maxX - br + br * k, y: rect.maxY))
    }
    path.addLine(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    if bl > 0 {
        path.addCurve(to: CGPoint(x: rect.minX, y: rect.maxY - bl), controlPoint1: CGPoint(x: rect.minX + bl - bl * k, y: rect.maxY), controlPoint2: CGPoint(x: rect.minX, y: rect.maxY - bl + bl * k))
    }
    path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    if tl > 0 {
        path.addCurve(to: CGPoint(x: rect.minX + tl, y: rect.minY), controlPoint1: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY), controlPoint2: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY))
    }
    path.close()
    return path
}

final class IOSSharedLayoutDiagnostics {
    var paintedMissingGlyphCount = 0
    var issues: [String: [String]] = [:]
}

/// A UIKit canvas that paints the shared layout tree exactly where
/// `dui layout-boxes` placed it. It performs no native layout of CSS boxes or
/// text fragments; native controls are the only child views and are positioned
/// at the same exact rectangles.
final class IOSSharedLayoutView: UIView {
    var model: SourceModel
    var tree: SharedLayoutTree
    var environment: RenderEnvironment
    var unresolvedLabels: Bool
    private var resolver: SwiftUIStyleResolver
    private var context: IOSSharedStyleContext
    private var nativeControls: [String: UIView] = [:]
    private let diagnostics: IOSSharedLayoutDiagnostics

    init(
        model: SourceModel,
        tree: SharedLayoutTree,
        environment: RenderEnvironment,
        diagnostics: IOSSharedLayoutDiagnostics,
        unresolvedLabels: Bool = true
    ) {
        self.model = model
        self.tree = tree
        self.environment = environment
        self.unresolvedLabels = unresolvedLabels
        self.diagnostics = diagnostics
        let rootFontSize = model.documentStyle?.rootFontSize.map { $0.value * ($0.unit == "rem" ? 16 : 1) } ?? 16
        resolver = SwiftUIStyleResolver(model: model, environment: environment, rootFontSize: rootFontSize)
        context = IOSSharedStyleContext()
        super.init(frame: CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height))
        isOpaque = true
        contentMode = .redraw
        prepareContext()
        syncNativeControls()
    }

    required init?(coder: NSCoder) { nil }

    func update(model: SourceModel, tree: SharedLayoutTree, environment: RenderEnvironment, unresolvedLabels: Bool = true) {
        self.model = model
        self.tree = tree
        self.environment = environment
        self.unresolvedLabels = unresolvedLabels
        let rootFontSize = model.documentStyle?.rootFontSize.map { $0.value * ($0.unit == "rem" ? 16 : 1) } ?? 16
        resolver = SwiftUIStyleResolver(model: model, environment: environment, rootFontSize: rootFontSize)
        frame = CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height)
        prepareContext()
        syncNativeControls()
        invalidateIntrinsicContentSize()
        setNeedsDisplay()
    }

    override var intrinsicContentSize: CGSize { CGSize(width: tree.viewport.width, height: tree.viewport.height) }

    private func prepareContext() {
        var nodes: [String: ModelNode] = [:]
        var elements: [String: ElementNode] = [:]
        func collect(_ node: ModelNode) {
            nodes[node.id] = node
            if case .element(let element) = node { elements[element.id] = element }
            switch node {
            case .element(let element): element.children.forEach(collect)
            case .layer(let layer): layer.children.forEach(collect)
            case .fragment(let fragment): fragment.children.forEach(collect)
            case .text, .placeholder, .unsupported: break
            }
        }
        let component = model.components.first(where: { $0.id == tree.component }) ?? model.components.first
        if let component { collect(component.root) }

        var inherited = SwiftUIResolvedStyle()
        if let document = model.documentStyle {
            inherited = resolver.resolvedStyle(declarations: document.root?.style ?? [], parent: inherited)
            inherited = resolver.resolvedStyle(declarations: document.body?.style ?? [], parent: inherited)
        }
        var styles: [String: SwiftUIResolvedStyle] = [:]
        var collectedIssues: [String: [String]] = [:]
        func walk(_ node: ModelNode, parent: SwiftUIResolvedStyle) {
            var style = parent
            switch node {
            case .element(let element):
                style = resolver.resolvedStyle(declarations: element.style, unresolvedStyle: element.unresolvedStyle, parent: parent)
                style = swiftUIApplyUserAgentDefaults(style: style, tag: element.tag, role: element.role)
                style = swiftUIAnnotateDecorationDetailsUnsupported(style: style)
                style = swiftUIAnnotateSecondaryAlignmentUnsupported(style: style, direction: nil, sharedLayout: true)
                element.children.forEach { walk($0, parent: style) }
            case .layer(let layer):
                style = resolver.resolvedStyle(declarations: layer.style, parent: parent)
                style = swiftUIAnnotateDecorationDetailsUnsupported(style: style)
                style = swiftUIAnnotateSecondaryAlignmentUnsupported(style: style, direction: nil, sharedLayout: true)
                layer.children.forEach { walk($0, parent: style) }
            case .fragment(let fragment):
                fragment.children.forEach { walk($0, parent: style) }
            case .text, .placeholder, .unsupported:
                break
            }
            if !style.issues.isEmpty {
                collectedIssues[node.id] = style.issues.map(\.detail)
            }
            styles[node.id] = style
        }
        if let component { walk(component.root, parent: inherited) }
        diagnostics.issues = collectedIssues
        context = IOSSharedStyleContext(styles: styles, nodes: nodes, elementNodes: elements)
    }

    private func style(for id: String) -> SwiftUIResolvedStyle {
        context.styles[id] ?? SwiftUIResolvedStyle()
    }

    private func paintStyle(for box: SharedLayoutBox) -> SwiftUIResolvedStyle {
        guard let element = context.elementNodes[box.id] else { return style(for: box.id) }
        let style = style(for: box.id)
        if iosSharedControlAppearance(element, style: style, environment: environment, resolver: resolver) == "native" {
            var filtered = SwiftUIResolvedStyle()
            for property in iosSharedControlTextProperties {
                if let value = style.values[property] { filtered.values[property] = value }
            }
            filtered.declared = style.declared.intersection(iosSharedControlTextProperties)
            return filtered
        }
        return style
    }

    private func syncNativeControls() {
        for view in nativeControls.values { view.removeFromSuperview() }
        nativeControls.removeAll()
        func visit(_ box: SharedLayoutBox) {
            if let element = context.elementNodes[box.id] {
                let style = style(for: box.id)
                if iosSharedControlAppearance(element, style: style, environment: environment, resolver: resolver) == "native",
                   let control = makeNativeControl(element, box: box, style: style) {
                    control.frame = CGRect(x: box.x, y: box.y, width: box.width, height: box.height)
                    control.autoresizingMask = []
                    addSubview(control)
                    nativeControls[box.id] = control
                }
            }
            box.children.forEach(visit)
        }
        visit(tree.root)
    }

    private func makeNativeControl(_ element: ElementNode, box: SharedLayoutBox, style: SwiftUIResolvedStyle) -> UIView? {
        let text = iosSharedControlDisplayText(element)
        switch element.tag.lowercased() {
        case "button":
            let button = UIButton(type: .system)
            button.setTitle(text, for: .normal)
            button.isUserInteractionEnabled = false
            return button
        case "select":
            let button = UIButton(type: .system)
            button.setTitle(text, for: .normal)
            button.isUserInteractionEnabled = false
            return button
        case "input":
            let type = iosSharedLiteralString(element.props["type"])?.lowercased() ?? "text"
            if type == "checkbox" || type == "radio" {
                let button = UIButton(type: .system)
                button.setTitle(text, for: .normal)
                button.isUserInteractionEnabled = false
                return button
            }
            let field = UITextField(frame: .zero)
            field.text = text
            field.borderStyle = .roundedRect
            field.isEnabled = false
            return field
        case "textarea":
            let view = UITextView(frame: .zero)
            view.text = text
            view.isEditable = false
            view.isScrollEnabled = false
            return view
        case "progress", "meter":
            let progress = UIProgressView(progressViewStyle: .bar)
            progress.progress = Float(sharedNumberProp(element.props["value"]) ?? 0)
            progress.observedProgress = nil
            if let maximum = sharedNumberProp(element.props["max"]), maximum > 0 {
                progress.progress = Float((sharedNumberProp(element.props["value"]) ?? 0) / maximum)
            }
            return progress
        default:
            return nil
        }
    }

    private func sharedNumberProp(_ expr: Expr?) -> Double? {
        guard case .literal(.number(let value))? = expr else { return nil }
        return value
    }

    override func draw(_ dirtyRect: CGRect) {
        guard let cg = UIGraphicsGetCurrentContext() else { return }
        diagnostics.paintedMissingGlyphCount = 0
        if let bodyBackground = documentBackgroundColor() {
            bodyBackground.setFill()
            cg.fill(CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height))
        } else {
            UIColor.white.setFill()
            cg.fill(CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height))
        }
        drawBox(tree.root, context: cg)
    }

    private func documentBackgroundColor() -> UIColor? {
        guard let root = context.nodes[tree.root.id] else { return nil }
        return iosSharedColor(style(for: root.id), "backgroundColor") ?? iosSharedColor(style(for: root.id), "background")
    }

    private func drawBox(_ box: SharedLayoutBox, context cg: CGContext) {
        guard box.width > 0 || box.height > 0 else { return }
        let frame = CGRect(x: box.x, y: box.y, width: box.width, height: box.height)
        let style = paintStyle(for: box)
        let element = context.elementNodes[box.id]
        let isNative = element.map { iosSharedControlAppearance($0, style: self.style(for: box.id), environment: environment, resolver: resolver) == "native" } ?? false
        cg.saveGState()
        if let opacity = optionalNumber(style, "opacity") { cg.setAlpha(max(0, min(1, opacity))) }
        let overflowX = style.keyword("overflowX", default: "visible")
        let overflowY = style.keyword("overflowY", default: "visible")
        if overflowX == "hidden" || overflowX == "clip" || overflowY == "hidden" || overflowY == "clip" {
            iosSharedRoundedPath(frame, radii: cornerRadii(frame, style: style)).addClip()
        }
        if !isNative {
            drawElementFill(frame, style: style, context: cg)
        }
        if element?.tag.lowercased() == "svg", let element {
            drawSVG(element, in: frame, style: style, context: cg)
        }
        if !box.textLines.isEmpty && !isNative {
            drawFragments(box.textLines, in: frame, box: box)
        } else if !isNative, let element, ["input", "textarea", "select"].contains(element.tag.lowercased()) {
            drawControlText(element, in: frame, style: style)
        }
        for child in box.children.sorted(by: iosSharedChildOrder) {
            // A closed html select does not paint its option elements. The selected
            // option text is painted by the control itself instead.
            if element?.tag.lowercased() == "select", child.tag?.lowercased() == "option" { continue }
            drawBox(child, context: cg)
        }
        if !isNative {
            drawElementBorder(frame, style: style)
        }
        drawIssueOutline(frame, style: self.style(for: box.id))
        cg.restoreGState()
    }

    private func iosSharedChildOrder(_ lhs: SharedLayoutBox, _ rhs: SharedLayoutBox) -> Bool {
        let lz = Int(optionalNumber(style(for: lhs.id), "zIndex") ?? 0)
        let rz = Int(optionalNumber(style(for: rhs.id), "zIndex") ?? 0)
        if lz == rz { return false }
        return lz < rz
    }

    private func optionalNumber(_ style: SwiftUIResolvedStyle, _ property: String) -> Double? {
        if case .number(let value) = style.values[property] { return value }
        return nil
    }

    private func cornerRadii(_ rect: CGRect, style: SwiftUIResolvedStyle) -> CornerRadii {
        let fontSize = fontSize(style)
        func radius(_ property: String) -> Double? {
            scalar(style, property, axis: .horizontal, fontSize: fontSize, frame: rect)
        }
        let fallback = radius("borderRadius") ?? 0
        var radii = CornerRadii()
        radii.topLeft = radius("borderTopLeftRadius") ?? fallback
        radii.topRight = radius("borderTopRightRadius") ?? fallback
        radii.bottomRight = radius("borderBottomRightRadius") ?? fallback
        radii.bottomLeft = radius("borderBottomLeftRadius") ?? fallback
        var scale = 1.0
        if radii.topLeft + radii.topRight > rect.width, radii.topLeft + radii.topRight > 0 {
            scale = min(scale, rect.width / (radii.topLeft + radii.topRight))
        }
        if radii.bottomLeft + radii.bottomRight > rect.width, radii.bottomLeft + radii.bottomRight > 0 {
            scale = min(scale, rect.width / (radii.bottomLeft + radii.bottomRight))
        }
        if radii.topLeft + radii.bottomLeft > rect.height, radii.topLeft + radii.bottomLeft > 0 {
            scale = min(scale, rect.height / (radii.topLeft + radii.bottomLeft))
        }
        if radii.topRight + radii.bottomRight > rect.height, radii.topRight + radii.bottomRight > 0 {
            scale = min(scale, rect.height / (radii.topRight + radii.bottomRight))
        }
        radii.topLeft *= scale
        radii.topRight *= scale
        radii.bottomRight *= scale
        radii.bottomLeft *= scale
        return radii
    }

    private func scalar(_ style: SwiftUIResolvedStyle, _ property: String, axis: SwiftUILengthAxis, fontSize: Double, frame: CGRect) -> Double? {
        iosSharedScalar(style, property, axis: axis, fontSize: fontSize, width: frame.width, height: frame.height, resolver: resolver)
    }

    private func drawElementFill(_ rect: CGRect, style: SwiftUIResolvedStyle, context cg: CGContext) {
        guard rect.width > 0, rect.height > 0 else { return }
        let fontSize = fontSize(style)
        let path = iosSharedRoundedPath(rect, radii: cornerRadii(rect, style: style))
        if case .fillLayers(let layers)? = style.values["fillLayers"], !layers.isEmpty {
            cg.saveGState()
            path.addClip()
            let borderInsets = EdgeInsets(
                top: scalar(style, "borderTopWidth", axis: .vertical, fontSize: fontSize, frame: rect) ?? 0,
                leading: scalar(style, "borderLeftWidth", axis: .horizontal, fontSize: fontSize, frame: rect) ?? 0,
                bottom: scalar(style, "borderBottomWidth", axis: .vertical, fontSize: fontSize, frame: rect) ?? 0,
                trailing: scalar(style, "borderRightWidth", axis: .horizontal, fontSize: fontSize, frame: rect) ?? 0
            )
            let paddingInsets = EdgeInsets(
                top: scalar(style, "paddingTop", axis: .vertical, fontSize: fontSize, frame: rect) ?? 0,
                leading: scalar(style, "paddingLeft", axis: .horizontal, fontSize: fontSize, frame: rect) ?? 0,
                bottom: scalar(style, "paddingBottom", axis: .vertical, fontSize: fontSize, frame: rect) ?? 0,
                trailing: scalar(style, "paddingRight", axis: .horizontal, fontSize: fontSize, frame: rect) ?? 0
            )
            DuiFillLayerPainter(layers: layers, resolver: resolver, fontSize: fontSize, borderInsets: borderInsets, paddingInsets: paddingInsets).draw(in: rect, context: cg)
            cg.restoreGState()
        } else if let color = iosSharedColor(style, "backgroundColor") ?? iosSharedColor(style, "background") {
            color.setFill()
            path.fill()
        }
    }

    private func drawIssueOutline(_ rect: CGRect, style: SwiftUIResolvedStyle) {
        let alwaysFlaggedProperties: Set<String> = [
            "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
            "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
        ]
        let hasAlwaysFlagged = style.issues.contains(where: { $0.unrenderable && alwaysFlaggedProperties.contains($0.property) })
        let hasVisibleIssue = hasAlwaysFlagged || (unresolvedLabels && !style.issues.isEmpty)
        guard rect.width > 1, rect.height > 1, hasVisibleIssue else { return }
        let path = UIBezierPath(rect: rect.insetBy(dx: 0.5, dy: 0.5))
        UIColor(red: 217 / 255, green: 119 / 255, blue: 6 / 255, alpha: 1).setStroke()
        path.lineWidth = 1
        path.setLineDash([3, 2], count: 2, phase: 0)
        path.stroke()
    }

    private func drawElementBorder(_ rect: CGRect, style: SwiftUIResolvedStyle) {
        guard rect.width > 0, rect.height > 0 else { return }
        let fontSize = fontSize(style)
        func edge(_ side: String) -> (width: Double, color: UIColor?, lineStyle: String) {
            let width = scalar(style, "border\(side)Width", axis: .horizontal, fontSize: fontSize, frame: rect)
                ?? scalar(style, "borderWidth", axis: .horizontal, fontSize: fontSize, frame: rect) ?? 0
            let color = iosSharedColor(style, "border\(side)Color") ?? iosSharedColor(style, "borderColor") ?? .black
            let lineStyle = style.keyword("border\(side)Style", default: style.keyword("borderStyle", default: "none"))
            return (width, color, lineStyle)
        }
        let edges = [edge("Top"), edge("Right"), edge("Bottom"), edge("Left")]
        guard let width = edges.map(\.width).max(), width > 0 else { return }
        guard edges.allSatisfy({ $0.lineStyle != "none" && $0.lineStyle != "hidden" }) else { return }
        let color = edges[0].color ?? .black
        color.setStroke()
        var radii = cornerRadii(rect, style: style)
        radii.topLeft = max(0, radii.topLeft - width / 2)
        radii.topRight = max(0, radii.topRight - width / 2)
        radii.bottomRight = max(0, radii.bottomRight - width / 2)
        radii.bottomLeft = max(0, radii.bottomLeft - width / 2)
        let path = iosSharedRoundedPath(rect.insetBy(dx: width / 2, dy: width / 2), radii: radii)
        path.lineWidth = width
        if edges.contains(where: { $0.lineStyle == "dashed" }) {
            path.setLineDash([width * 3, width * 2], count: 2, phase: 0)
        } else if edges.contains(where: { $0.lineStyle == "dotted" }) {
            path.setLineDash([width, width], count: 2, phase: 0)
        }
        path.stroke()
    }

    private func drawSVG(_ element: ElementNode, in rect: CGRect, style: SwiftUIResolvedStyle, context: CGContext) {
        guard rect.width > 0, rect.height > 0 else { return }
        let color = style.color("color")
        DuiSVGDocument(root: element, intrinsicWidth: rect.width, intrinsicHeight: rect.height, currentColor: color).draw(in: rect, context: context)
    }

    private func drawFragments(_ fragments: [SharedTextLineFragment], in frame: CGRect, box: SharedLayoutBox) {
        for fragment in fragments where !fragment.text.isEmpty {
            let ownerId = fragment.nodeId ?? box.id
            let ownerStyle = style(for: ownerId)
            let fallback = iosSharedColor(style(for: box.id), "color") ?? .label
            let color = iosSharedColor(ownerStyle, "color") ?? fallback
            let decoration = ownerStyle.keyword("textDecorationLine", default: "none")
            let attributed = CoreTextMeasure.attributedString(
                text: fragment.text,
                family: fragment.style.font.family,
                size: fragment.style.font.size,
                weight: fragment.style.font.weight,
                italic: fragment.style.font.italic,
                letterSpacing: fragment.style.font.letterSpacing,
                color: color,
                decoration: decoration == "none" ? nil : decoration
            )
            // The fragment baseline is exact shared-layout output. Subtract the measured
            // ascent to obtain UIKit's upper-left string-drawing origin.
            let measured = CoreTextMeasure.measureRun(
                text: fragment.text,
                family: fragment.style.font.family,
                size: fragment.style.font.size,
                weight: fragment.style.font.weight,
                italic: fragment.style.font.italic,
                letterSpacing: fragment.style.font.letterSpacing
            )
            diagnostics.paintedMissingGlyphCount += measured.missingGlyphs
            let x = frame.minX + fragment.x
            let y = frame.minY + fragment.baseline - measured.ascent
            attributed.draw(at: CGPoint(x: x, y: y))
        }
    }

    private func drawControlText(_ element: ElementNode, in frame: CGRect, style: SwiftUIResolvedStyle) {
        var text = iosSharedControlDisplayText(element)
        guard !text.isEmpty else { return }
        switch style.keyword("textTransform", default: "none") {
        case "uppercase": text = text.uppercased()
        case "lowercase": text = text.lowercased()
        case "capitalize": text = text.capitalized
        default: break
        }
        let fontSize = fontSize(style)
        let family: String
        if case .keyword(let list) = style.values["fontFamily"] { family = list } else { family = "sans-serif" }
        let weight = style.number("fontWeight", default: 400)
        let italic = style.keyword("fontStyle", default: "normal") == "italic"
        let letterSpacing = scalar(style, "letterSpacing", axis: .font, fontSize: fontSize, frame: frame) ?? 0
        let color = iosSharedColor(style, "color") ?? .label
        let decoration = style.keyword("textDecorationLine", default: "none")
        let attributed = CoreTextMeasure.attributedString(
            text: text,
            family: family,
            size: fontSize,
            weight: weight,
            italic: italic,
            letterSpacing: letterSpacing,
            color: color,
            decoration: decoration == "none" ? nil : decoration
        )
        let measured = CoreTextMeasure.measureLayoutText(
            text: text,
            family: family,
            size: fontSize,
            weight: weight,
            italic: italic,
            letterSpacing: letterSpacing,
            lineHeight: resolver.lineHeight(style.values["lineHeight"], fontSize: fontSize, containerWidth: frame.width, containerHeight: frame.height),
            whiteSpace: style.keyword("whiteSpace", default: "normal"),
            availableWidth: frame.width
        )
        let horizontalPadding = controlTextInset(element, style: style, frame: frame)
        let maxWidth = max(0, frame.width - horizontalPadding.left - horizontalPadding.right)
        let x: Double
        switch style.keyword("textAlign", default: "start") {
        case "center": x = frame.minX + horizontalPadding.left + max(0, (maxWidth - measured.width) / 2)
        case "right", "end": x = frame.minX + frame.width - horizontalPadding.right - measured.width
        default: x = frame.minX + horizontalPadding.left
        }
        diagnostics.paintedMissingGlyphCount += measured.missingGlyphs
        let y = frame.minY + max(0, (frame.height - measured.height) / 2)
        attributed.draw(at: CGPoint(x: x, y: y))
    }

    private func controlTextInset(_ element: ElementNode, style: SwiftUIResolvedStyle, frame: CGRect) -> (left: Double, right: Double) {
        let fontSize = fontSize(style)
        func scalarValue(_ name: String) -> Double {
            scalar(style, name, axis: .horizontal, fontSize: fontSize, frame: frame) ?? 0
        }
        let start = scalarValue("paddingStart")
        let end = scalarValue("paddingEnd")
        let leftWidth = scalarValue("borderLeftWidth")
        let rightWidth = scalarValue("borderRightWidth")
        if style.keyword("writingDirection", default: "ltr") == "rtl" {
            return (end + leftWidth, start + rightWidth)
        }
        return (start + leftWidth, end + rightWidth)
    }

    private func fontSize(_ style: SwiftUIResolvedStyle) -> Double {
        iosSharedScalar(style, "fontSize", axis: .font, fontSize: 16, width: environment.viewportWidth, height: environment.viewportHeight, resolver: resolver) ?? 16
    }
}

struct IOSSharedLayoutRepresentable: UIViewRepresentable {
    let model: SourceModel
    let tree: SharedLayoutTree
    let environment: RenderEnvironment
    let diagnostics: IOSSharedLayoutDiagnostics
    let unresolvedLabels: Bool

    func makeUIView(context: Context) -> IOSSharedLayoutView {
        IOSSharedLayoutView(
            model: model,
            tree: tree,
            environment: environment,
            diagnostics: diagnostics,
            unresolvedLabels: unresolvedLabels
        )
    }

    func updateUIView(_ uiView: IOSSharedLayoutView, context: Context) {
        uiView.update(model: model, tree: tree, environment: environment, unresolvedLabels: unresolvedLabels)
    }
}
