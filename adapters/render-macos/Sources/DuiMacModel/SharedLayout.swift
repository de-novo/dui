import AppKit
import CoreText
import Foundation

private let sharedControlTags: Set<String> = ["button", "input", "meter", "progress", "select", "textarea"]
private let sharedControlBoxProperties: Set<String> = [
    "background", "backgroundColor", "fillLayers", "borderColor", "borderStyle", "borderWidth",
    "borderTopColor", "borderTopStyle", "borderTopWidth", "borderRightColor", "borderRightStyle",
    "borderRightWidth", "borderBottomColor", "borderBottomStyle", "borderBottomWidth",
    "borderLeftColor", "borderLeftStyle", "borderLeftWidth", "borderRadius", "borderTopLeftRadius",
    "borderTopRightRadius", "borderBottomLeftRadius", "borderBottomRightRadius", "boxShadow",
]
private let sharedControlTextProperties: Set<String> = [
    "color", "fontFamily", "fontSize", "fontStyle", "fontWeight", "letterSpacing", "lineHeight",
    "textAlign", "textDecorationLine", "textTransform", "whiteSpace",
]
private let sharedNativeAppearances: [String: Set<String>] = [
    "button": ["push-button", "square-button"],
    "input": ["textfield", "searchfield", "checkbox", "radio", "range"],
    "meter": ["meter"],
    "progress": ["progress-bar"],
    "select": ["menulist", "menulist-button"],
    "textarea": ["textfield"],
]

private struct SharedStyleContext {
    var styles: [String: NativeResolvedStyle] = [:]
    var nodes: [String: ModelNode] = [:]
    var elementNodes: [String: ElementNode] = [:]
}

private func sharedLiteralString(_ expr: Expr?) -> String? {
    guard case .literal(.string(let value))? = expr else { return nil }
    return value
}

private func sharedExprText(_ expr: Expr) -> String? {
    switch expr {
    case .literal(.string(let value)): return value
    case .literal(.number(let value)):
        return value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value)
    case .literal(.bool(let value)): return value ? "true" : "false"
    default: return nil
    }
}

private func sharedSubtreeText(_ node: ModelNode) -> String {
    switch node {
    case .text(let text):
        return text.parts.compactMap(sharedExprText).joined()
    case .element(let element):
        return element.children.map(sharedSubtreeText).joined()
    case .layer(let layer):
        return layer.children.map(sharedSubtreeText).joined()
    case .fragment(let fragment):
        return fragment.children.map(sharedSubtreeText).joined()
    case .placeholder, .unsupported:
        return ""
    }
}

private func sharedSelectOptions(_ nodes: [ModelNode]) -> [ElementNode] {
    var options: [ElementNode] = []
    for node in nodes {
        switch node {
        case .element(let element) where element.tag.lowercased() == "option":
            options.append(element)
        case .element(let element) where element.tag.lowercased() == "optgroup":
            options.append(contentsOf: sharedSelectOptions(element.children))
        case .fragment(let fragment):
            options.append(contentsOf: sharedSelectOptions(fragment.children))
        case .layer(let layer):
            options.append(contentsOf: sharedSelectOptions(layer.children))
        default:
            break
        }
    }
    return options
}

private func sharedSelectedPropPresent(_ expr: Expr?) -> Bool {
    guard let expr else { return false }
    if case .literal(.bool(false)) = expr { return false }
    if case .literal(.null) = expr { return false }
    if case .undefined = expr { return false }
    return true
}

private func sharedSelectDisplayText(_ element: ElementNode) -> String {
    let options = sharedSelectOptions(element.children)
    guard !options.isEmpty else { return "" }
    func optionValue(_ option: ElementNode) -> String {
        sharedExprTextOrNil(option.props["value"]) ?? sharedSubtreeText(.element(option))
    }
    if let value = sharedExprTextOrNil(element.props["value"]),
       let option = options.first(where: { optionValue($0) == value }) {
        return sharedSubtreeText(.element(option))
    }
    if let option = options.first(where: { sharedSelectedPropPresent($0.props["selected"]) }) {
        return sharedSubtreeText(.element(option))
    }
    return sharedSubtreeText(.element(options[0]))
}

private func sharedControlDisplayText(_ element: ElementNode) -> String {
    switch element.tag.lowercased() {
    case "select":
        return sharedSelectDisplayText(element)
    case "input":
        return sharedExprTextOrNil(element.props["value"]) ?? sharedExprTextOrNil(element.props["placeholder"]) ?? ""
    case "textarea":
        return sharedExprTextOrNil(element.props["value"]) ?? sharedExprTextOrNil(element.props["placeholder"]) ?? sharedSubtreeText(.element(element))
    default:
        return sharedSubtreeText(.element(element))
    }
}

private func sharedExprTextOrNil(_ expr: Expr?) -> String? {
    guard let expr else { return nil }
    return sharedExprText(expr)
}

private func sharedControlAppearance(_ element: ElementNode, style: NativeResolvedStyle, environment: RenderEnvironment, resolver: NativeStyleResolver) -> String {
    let tag = element.tag.lowercased()
    guard sharedControlTags.contains(tag) else { return "css" }
    if tag == "input", sharedLiteralString(element.props["type"])?.lowercased() == "hidden" { return "css" }
    var authorStyled = false
    for declaration in element.style where sharedControlBoxProperties.contains(declaration.property) {
        guard declaration.when == nil || resolver.conditionHolds(declaration.when!) else { continue }
        if declaration.from?.syntax != "userAgent" { authorStyled = true }
    }
    if style.keyword("appearance", default: "") == "none" || authorStyled { return "css" }
    let appearance = style.keyword("appearance", default: "")
    if appearance == "auto" || sharedNativeAppearances[tag]?.contains(appearance) == true { return "native" }
    return "css"
}

private func sharedScalar(_ style: NativeResolvedStyle, _ property: String, axis: NativeLengthAxis, fontSize: Double, width: Double, height: Double, resolver: NativeStyleResolver) -> Double? {
    resolver.scalar(style.values[property], axis: axis, fontSize: fontSize, containerWidth: width, containerHeight: height)
}

private func sharedColor(_ style: NativeResolvedStyle, _ property: String) -> NSColor? {
    style.color(property)?.nsColor
}

private func sharedHex(_ color: NSColor) -> String {
    guard let rgb = color.usingColorSpace(.sRGB) else { return "#000000" }
    let r = Int((rgb.redComponent * 255).rounded())
    let g = Int((rgb.greenComponent * 255).rounded())
    let b = Int((rgb.blueComponent * 255).rounded())
    return String(format: "#%02x%02x%02x", r, g, b)
}

private func sharedRoundedPath(_ rect: CGRect, radii: CornerRadii) -> NSBezierPath {
    if radii.topLeft == radii.topRight, radii.topRight == radii.bottomRight, radii.bottomRight == radii.bottomLeft {
        if radii.topLeft == 0 { return NSBezierPath(rect: rect) }
        return NSBezierPath(roundedRect: rect, xRadius: radii.topLeft, yRadius: radii.topLeft)
    }
    let path = NSBezierPath()
    let k = 0.5522847498
    let tl = radii.topLeft
    let tr = radii.topRight
    let br = radii.bottomRight
    let bl = radii.bottomLeft
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.line(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    if tr > 0 {
        path.curve(to: CGPoint(x: rect.maxX, y: rect.minY + tr), controlPoint1: CGPoint(x: rect.maxX - tr + tr * k, y: rect.minY), controlPoint2: CGPoint(x: rect.maxX, y: rect.minY + tr - tr * k))
    }
    path.line(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    if br > 0 {
        path.curve(to: CGPoint(x: rect.maxX - br, y: rect.maxY), controlPoint1: CGPoint(x: rect.maxX, y: rect.maxY - br + br * k), controlPoint2: CGPoint(x: rect.maxX - br + br * k, y: rect.maxY))
    }
    path.line(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    if bl > 0 {
        path.curve(to: CGPoint(x: rect.minX, y: rect.maxY - bl), controlPoint1: CGPoint(x: rect.minX + bl - bl * k, y: rect.maxY), controlPoint2: CGPoint(x: rect.minX, y: rect.maxY - bl + bl * k))
    }
    path.line(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    if tl > 0 {
        path.curve(to: CGPoint(x: rect.minX + tl, y: rect.minY), controlPoint1: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY), controlPoint2: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY))
    }
    path.close()
    return path
}

/// A flipped AppKit canvas that paints the shared layout tree exactly where
/// `dui layout-boxes` placed it. It performs no native layout of CSS boxes or
/// text fragments; native controls are the only child views and are positioned
/// at the same exact rectangles.
public final class SharedLayoutView: NSView {
    public var model: SourceModel
    public var tree: SharedLayoutTree
    public var environment: RenderEnvironment
    public var unresolvedLabels: Bool
    private var resolver: NativeStyleResolver
    private var context: SharedStyleContext
    private var nativeControls: [String: NSView] = [:]
    private let diagnosticsStore: DuiDiagnosticStore?
    public private(set) var paintedMissingGlyphCount = 0
    public private(set) var diagnosticIssues: [String: [String]] = [:]

    public init(
        model: SourceModel,
        tree: SharedLayoutTree,
        environment: RenderEnvironment,
        unresolvedLabels: Bool = true,
        diagnosticsStore: DuiDiagnosticStore? = nil
    ) {
        self.model = model
        self.tree = tree
        self.environment = environment
        self.unresolvedLabels = unresolvedLabels
        self.diagnosticsStore = diagnosticsStore
        let rootFontSize = model.documentStyle?.rootFontSize.map { $0.value * ($0.unit == "rem" ? 16 : 1) } ?? 16
        resolver = NativeStyleResolver(model: model, environment: environment, rootFontSize: rootFontSize)
        context = SharedStyleContext()
        super.init(frame: CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height))
        wantsLayer = true
        prepareContext()
        syncNativeControls()
    }

    required init?(coder: NSCoder) { nil }

    public override var isFlipped: Bool { true }
    public override var intrinsicContentSize: NSSize { NSSize(width: tree.viewport.width, height: tree.viewport.height) }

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

        var inherited = NativeResolvedStyle()
        if let document = model.documentStyle {
            inherited = resolver.resolvedStyle(declarations: document.root?.style ?? [], parent: inherited)
            inherited = resolver.resolvedStyle(declarations: document.body?.style ?? [], parent: inherited)
        }
        var styles: [String: NativeResolvedStyle] = [:]
        var collectedIssues: [String: [String]] = [:]
        func walk(_ node: ModelNode, parent: NativeResolvedStyle) {
            var style = parent
            switch node {
            case .element(let element):
                style = resolver.resolvedStyle(declarations: element.style, unresolvedStyle: element.unresolvedStyle, parent: parent)
                style = nativeApplyUserAgentDefaults(style: style, tag: element.tag, role: element.role)
                style = nativeAnnotateDecorationDetailsUnsupported(style: style)
                style = nativeAnnotateSecondaryAlignmentUnsupported(style: style, direction: nil, parentDirection: nil, sharedLayout: true, rendererName: "macOS")
                element.children.forEach { walk($0, parent: style) }
            case .layer(let layer):
                style = resolver.resolvedStyle(declarations: layer.style, parent: parent)
                style = nativeAnnotateDecorationDetailsUnsupported(style: style)
                style = nativeAnnotateSecondaryAlignmentUnsupported(style: style, direction: nil, parentDirection: nil, sharedLayout: true, rendererName: "macOS")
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
        func collectBoxUnresolved(_ box: SharedLayoutBox) {
            if !box.unresolved.isEmpty {
                var list = collectedIssues[box.id] ?? []
                let existingProps = Set((styles[box.id]?.issues ?? []).map(\.property))
                for entry in box.unresolved where !existingProps.contains(entry) {
                    let detail = "unresolved: \(entry): layout box unresolved"
                    if !list.contains(detail) { list.append(detail) }
                }
                if !list.isEmpty { collectedIssues[box.id] = list }
            }
            box.children.forEach(collectBoxUnresolved)
        }
        collectBoxUnresolved(tree.root)
        diagnosticIssues = collectedIssues
        diagnosticsStore?.replace(collectedIssues)
        context = SharedStyleContext(styles: styles, nodes: nodes, elementNodes: elements)
    }

    private func style(for id: String) -> NativeResolvedStyle {
        context.styles[id] ?? NativeResolvedStyle()
    }

    private func paintStyle(for box: SharedLayoutBox) -> NativeResolvedStyle {
        guard let element = context.elementNodes[box.id] else { return style(for: box.id) }
        let style = style(for: box.id)
        if sharedControlAppearance(element, style: style, environment: environment, resolver: resolver) == "native" {
            var filtered = NativeResolvedStyle()
            for property in sharedControlTextProperties {
                if let value = style.values[property] { filtered.values[property] = value }
            }
            filtered.declared = style.declared.intersection(sharedControlTextProperties)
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
                if sharedControlAppearance(element, style: style, environment: environment, resolver: resolver) == "native",
                   let control = makeNativeControl(element, box: box, style: style) {
                    control.frame = CGRect(x: box.x, y: box.y, width: box.width, height: box.height)
                    addSubview(control)
                    nativeControls[box.id] = control
                }
            }
            box.children.forEach(visit)
        }
        visit(tree.root)
    }

    private func makeNativeControl(_ element: ElementNode, box: SharedLayoutBox, style: NativeResolvedStyle) -> NSView? {
        let text = sharedControlDisplayText(element)
        switch element.tag.lowercased() {
        case "button":
            let button = NSButton(title: text, target: nil, action: nil)
            button.isBordered = true
            return button
        case "select":
            let popup = NSPopUpButton(frame: .zero, pullsDown: false)
            popup.addItem(withTitle: text)
            return popup
        case "input":
            let type = sharedLiteralString(element.props["type"])?.lowercased() ?? "text"
            if type == "checkbox" || type == "radio" {
                let button = NSButton(checkboxWithTitle: text, target: nil, action: nil)
                if type == "radio" { button.setButtonType(.radio) }
                return button
            }
            let field = NSTextField(string: text)
            field.isBezeled = true
            field.bezelStyle = .roundedBezel
            field.isEditable = false
            return field
        case "textarea":
            let field = NSTextField(string: text)
            field.isBezeled = true
            field.isEditable = false
            return field
        case "progress":
            let indicator = NSProgressIndicator()
            indicator.style = .bar
            indicator.isIndeterminate = false
            indicator.doubleValue = sharedNumberProp(element.props["value"]) ?? 0
            indicator.minValue = 0
            indicator.maxValue = sharedNumberProp(element.props["max"]) ?? 1
            return indicator
        case "meter":
            let indicator = NSLevelIndicator()
            indicator.levelIndicatorStyle = .continuousCapacity
            indicator.minValue = 0
            indicator.maxValue = sharedNumberProp(element.props["max"]) ?? 1
            indicator.doubleValue = sharedNumberProp(element.props["value"]) ?? 0
            return indicator
        default:
            return nil
        }
    }

    private func sharedNumberProp(_ expr: Expr?) -> Double? {
        guard case .literal(.number(let value))? = expr else { return nil }
        return value
    }

    public override func draw(_ dirtyRect: NSRect) {
        guard let graphics = NSGraphicsContext.current else { return }
        paintedMissingGlyphCount = 0
        let cg = graphics.cgContext
        if let bodyBackground = documentBackgroundColor() {
            bodyBackground.setFill()
            CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height).fill()
        } else {
            NSColor.white.setFill()
            CGRect(x: 0, y: 0, width: tree.viewport.width, height: tree.viewport.height).fill()
        }
        drawBox(tree.root, context: cg)
    }

    private func documentBackgroundColor() -> NSColor? {
        guard let root = context.nodes[tree.root.id] else { return nil }
        return sharedColor(style(for: root.id), "backgroundColor") ?? sharedColor(style(for: root.id), "background")
    }

    private func drawBox(_ box: SharedLayoutBox, context cg: CGContext) {
        guard box.width > 0 || box.height > 0 else { return }
        let frame = CGRect(x: box.x, y: box.y, width: box.width, height: box.height)
        let style = paintStyle(for: box)
        let element = context.elementNodes[box.id]
        let isNative = element.map { sharedControlAppearance($0, style: self.style(for: box.id), environment: environment, resolver: resolver) == "native" } ?? false
        cg.saveGState()
        if let opacity = optionalNumber(style, "opacity") { cg.setAlpha(max(0, min(1, opacity))) }
        let overflowX = style.keyword("overflowX", default: "visible")
        let overflowY = style.keyword("overflowY", default: "visible")
        if overflowX == "hidden" || overflowX == "clip" || overflowY == "hidden" || overflowY == "clip" {
            sharedRoundedPath(frame, radii: cornerRadii(frame, style: style)).addClip()
        }
        if !isNative {
            drawElementFill(frame, style: style, context: cg)
        }
        if element?.tag.lowercased() == "svg", let element {
            drawSVG(element, in: frame, style: style)
        }
        if !box.textLines.isEmpty && !isNative {
            drawFragments(box.textLines, in: frame, box: box)
        } else if !isNative, let element, ["input", "textarea", "select"].contains(element.tag.lowercased()) {
            drawControlText(element, in: frame, style: style)
        }
        for child in box.children.sorted(by: sharedChildOrder) {
            // A closed html select does not paint its option elements. The selected
            // option text is painted by the control itself instead.
            if element?.tag.lowercased() == "select", child.tag?.lowercased() == "option" { continue }
            drawBox(child, context: cg)
        }
        if !isNative {
            drawElementBorder(frame, style: style)
        }
        drawIssueOutline(frame, style: self.style(for: box.id), box: box)
        cg.restoreGState()
    }

    private func sharedChildOrder(_ lhs: SharedLayoutBox, _ rhs: SharedLayoutBox) -> Bool {
        let lz = Int(optionalNumber(style(for: lhs.id), "zIndex") ?? 0)
        let rz = Int(optionalNumber(style(for: rhs.id), "zIndex") ?? 0)
        if lz == rz { return false }
        return lz < rz
    }

    private func optionalNumber(_ style: NativeResolvedStyle, _ property: String) -> Double? {
        if case .number(let value) = style.values[property] { return value }
        return nil
    }

    private func cornerRadii(_ rect: CGRect, style: NativeResolvedStyle) -> CornerRadii {
        let fontSize = fontSize(style)
        func radius(_ property: String) -> Double? {
            sharedScalar(style, property, axis: .horizontal, fontSize: fontSize, width: rect.width, height: rect.height, resolver: resolver)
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

    private func drawElementFill(_ rect: CGRect, style: NativeResolvedStyle, context cg: CGContext) {
        guard rect.width > 0, rect.height > 0 else { return }
        let path = sharedRoundedPath(rect, radii: cornerRadii(rect, style: style))
        if !DuiFillLayers.layers(style.values["fillLayers"]).isEmpty {
            cg.saveGState()
            path.addClip()
            DuiFillLayers.draw(style.values["fillLayers"], in: rect, context: cg)
            cg.restoreGState()
        } else if let color = sharedColor(style, "backgroundColor") ?? sharedColor(style, "background") {
            color.setFill()
            path.fill()
        }
    }

    private func drawIssueOutline(_ rect: CGRect, style: NativeResolvedStyle, box: SharedLayoutBox) {
        let alwaysFlaggedProperties: Set<String> = [
            "textDecorationColor", "textDecorationStyle", "textDecorationThickness",
            "textUnderlineOffset", "textUnderlinePosition", "textDecorationSkipInk",
        ]
        let hasAlwaysFlagged = style.issues.contains(where: { $0.unrenderable && alwaysFlaggedProperties.contains($0.property) })
        let hasVisibleIssue = hasAlwaysFlagged || (unresolvedLabels && (!style.issues.isEmpty || !box.unresolved.isEmpty))
        guard rect.width > 1, rect.height > 1, hasVisibleIssue else { return }
        let path = NSBezierPath(rect: rect.insetBy(dx: 0.5, dy: 0.5))
        NSColor(red: 217 / 255, green: 119 / 255, blue: 6 / 255, alpha: 1).setStroke()
        path.lineWidth = 1
        path.setLineDash([3, 2], count: 2, phase: 0)
        path.stroke()
    }

    private func drawElementBorder(_ rect: CGRect, style: NativeResolvedStyle) {
        guard rect.width > 0, rect.height > 0 else { return }
        let fontSize = fontSize(style)
        func edge(_ side: String) -> (width: Double, color: NSColor?, lineStyle: String) {
            let width = sharedScalar(style, "border\(side)Width", axis: .horizontal, fontSize: fontSize, width: rect.width, height: rect.height, resolver: resolver)
                ?? sharedScalar(style, "borderWidth", axis: .horizontal, fontSize: fontSize, width: rect.width, height: rect.height, resolver: resolver) ?? 0
            let color = sharedColor(style, "border\(side)Color") ?? sharedColor(style, "borderColor") ?? NSColor.black
            let lineStyle = style.keyword("border\(side)Style", default: style.keyword("borderStyle", default: "none"))
            return (width, color, lineStyle)
        }
        let edges = [edge("Top"), edge("Right"), edge("Bottom"), edge("Left")]
        guard let width = edges.map(\.width).max(), width > 0 else { return }
        guard edges.allSatisfy({ $0.lineStyle != "none" && $0.lineStyle != "hidden" }) else { return }
        let color = edges[0].color ?? NSColor.black
        color.setStroke()
        var radii = cornerRadii(rect, style: style)
        radii.topLeft = max(0, radii.topLeft - width / 2)
        radii.topRight = max(0, radii.topRight - width / 2)
        radii.bottomRight = max(0, radii.bottomRight - width / 2)
        radii.bottomLeft = max(0, radii.bottomLeft - width / 2)
        let path = sharedRoundedPath(rect.insetBy(dx: width / 2, dy: width / 2), radii: radii)
        path.lineWidth = width
        if edges.contains(where: { $0.lineStyle == "dashed" }) {
            path.setLineDash([width * 3, width * 2], count: 2, phase: 0)
        } else if edges.contains(where: { $0.lineStyle == "dotted" }) {
            path.setLineDash([width, width], count: 2, phase: 0)
        }
        path.stroke()
    }

    private func drawSVG(_ element: ElementNode, in rect: CGRect, style: NativeResolvedStyle) {
        guard rect.width > 0, rect.height > 0 else { return }
        var document = DuiSVGDocument(root: element)
        if let color = sharedColor(style, "color") {
            document.xml = document.xml.replacingOccurrences(of: "currentColor", with: sharedHex(color))
        }
        guard let data = document.xml.data(using: .utf8), let image = NSImage(data: data) else { return }
        image.draw(in: rect, from: .zero, operation: .sourceOver, fraction: 1, respectFlipped: true, hints: nil)
    }

    private func drawFragments(_ fragments: [SharedTextLineFragment], in frame: CGRect, box: SharedLayoutBox) {
        for fragment in fragments where !fragment.text.isEmpty {
            let ownerId = fragment.nodeId ?? box.id
            let ownerStyle = style(for: ownerId)
            let fallback = sharedColor(style(for: box.id), "color") ?? NSColor.labelColor
            let color = sharedColor(ownerStyle, "color") ?? fallback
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
            // CTLine and Cocoa's string drawing use an upper-left text origin in this flipped
            // view. The fragment baseline carries the exact shared-layout baseline relative to
            // the border box; subtract the measured ascent to obtain that upper-left origin.
            let measured = CoreTextMeasure.measureRun(
                text: fragment.text,
                family: fragment.style.font.family,
                size: fragment.style.font.size,
                weight: fragment.style.font.weight,
                italic: fragment.style.font.italic,
                letterSpacing: fragment.style.font.letterSpacing
            )
            paintedMissingGlyphCount += measured.missingGlyphs
            let x = frame.minX + fragment.x
            let y = frame.minY + fragment.baseline - measured.ascent
            attributed.draw(at: CGPoint(x: x, y: y))
        }
    }

    private func drawControlText(_ element: ElementNode, in frame: CGRect, style: NativeResolvedStyle) {
        var text = sharedControlDisplayText(element)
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
        let letterSpacing = sharedScalar(style, "letterSpacing", axis: .font, fontSize: fontSize, width: frame.width, height: frame.height, resolver: resolver) ?? 0
        let color = sharedColor(style, "color") ?? NSColor.labelColor
        let attributed = CoreTextMeasure.attributedString(
            text: text,
            family: family,
            size: fontSize,
            weight: weight,
            italic: italic,
            letterSpacing: letterSpacing,
            color: color,
            decoration: style.keyword("textDecorationLine", default: "none") == "none" ? nil : style.keyword("textDecorationLine", default: "none")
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
        paintedMissingGlyphCount += measured.missingGlyphs
        let y = frame.minY + max(0, (frame.height - measured.height) / 2)
        attributed.draw(at: CGPoint(x: x, y: y))
    }

    private func controlTextInset(_ element: ElementNode, style: NativeResolvedStyle, frame: CGRect) -> (left: Double, right: Double) {
        let fontSize = fontSize(style)
        func scalar(_ name: String) -> Double {
            sharedScalar(style, name, axis: .horizontal, fontSize: fontSize, width: frame.width, height: frame.height, resolver: resolver) ?? 0
        }
        let start = scalar("paddingStart")
        let end = scalar("paddingEnd")
        let leftWidth = scalar("borderLeftWidth")
        let rightWidth = scalar("borderRightWidth")
        if style.keyword("writingDirection", default: "ltr") == "rtl" {
            return (end + leftWidth, start + rightWidth)
        }
        return (start + leftWidth, end + rightWidth)
    }

    private func fontSize(_ style: NativeResolvedStyle) -> Double {
        sharedScalar(style, "fontSize", axis: .font, fontSize: 16, width: environment.viewportWidth, height: environment.viewportHeight, resolver: resolver) ?? 16
    }
}
