import DuiMacModel
import SwiftUI

public struct SwiftUINativeModelView: View {
    let model: SourceModel
    let viewportWidth: Double
    let viewportHeight: Double
    let environment: RenderEnvironment
    private let resolver: SwiftUIStyleResolver
    private let documentParent: SwiftUIResolvedStyle

    public init(model: SourceModel, environment: RenderEnvironment) {
        self.init(model: model, viewportWidth: environment.viewportWidth, viewportHeight: environment.viewportHeight)
    }

    public init(model: SourceModel, viewportWidth: Double, viewportHeight: Double) {
        self.model = model
        self.viewportWidth = viewportWidth
        self.viewportHeight = viewportHeight
        let environment = RenderEnvironment(viewportWidth: viewportWidth, viewportHeight: viewportHeight)
        self.environment = environment
        let resolver = SwiftUIStyleResolver(model: model, environment: environment)
        self.resolver = resolver
        let root = resolver.documentStyle(model.documentStyle?.root)
        let body = resolver.documentStyle(model.documentStyle?.body)
        var parent = root
        for (key, value) in body.values { parent.values[key] = value }
        parent.issues.append(contentsOf: body.issues)
        documentParent = parent
    }

    public var body: some View {
        let rootComponent = model.components.first
        return ZStack(alignment: .topLeading) {
            canvasColor(rootComponent).map(swiftUIColor) ?? Color.white
            if let rootComponent {
                nodeView(rootComponent.root, parent: documentParent)
            } else {
                SwiftUIPlaceholderBox(reason: "unrenderable: model has no root component")
            }
        }
        .frame(width: viewportWidth, height: viewportHeight, alignment: .topLeading)
        .clipped()
    }

    private func canvasColor(_ component: Component?) -> RGBAColor? {
        func color(_ style: SwiftUIResolvedStyle) -> RGBAColor? {
            if case .color(let hex) = style.values["background"] { return RGBAColor(hex: hex) }
            return nil
        }
        let rootDocument = resolver.documentStyle(model.documentStyle?.root)
        let bodyDocument = resolver.documentStyle(model.documentStyle?.body)
        if let color = color(rootDocument), !transparent(color) { return color }
        if let color = color(bodyDocument), !transparent(color) { return color }
        if case .element(let element) = component?.root {
            let style = resolver.resolvedStyle(declarations: element.style, unresolvedStyle: element.unresolvedStyle, parent: documentParent)
            if let color = color(style), !transparent(color) { return color }
        }
        return nil
    }

    private func nodeView(_ node: ModelNode, parent: SwiftUIResolvedStyle) -> AnyView {
        switch node {
        case .element(let element):
            return elementView(id: element.id, tag: element.tag, style: element.style, unresolvedStyle: element.unresolvedStyle, children: element.children, parent: parent)
        case .layer(let layer):
            return elementView(id: layer.id, tag: "layer", style: layer.style, unresolvedStyle: [], children: layer.children, parent: parent)
        case .text(let text):
            return textView(text, parent: parent)
        case .fragment(let fragment):
            let content = fragmentChildren(fragment.children, parent: parent)
            return AnyView(
                DuiElementLayout(style: SwiftUIResolvedStyle(), resolver: resolver) { content }
                    .layoutValue(key: DuiChildLayoutKey.self, value: DuiChildLayoutInfo(style: SwiftUIResolvedStyle(), intrinsic: false))
            )
        case .placeholder(let placeholder):
            return leafPlaceholder("placeholder: \(placeholder.reason)", style: SwiftUIResolvedStyle())
        case .unsupported(let unsupported):
            return leafPlaceholder("unrenderable: \(unsupported.nodeKind)", style: unsupportedStyle(unsupported))
        }
    }

    private func unexpandedStyle(_ kind: String) -> SwiftUIResolvedStyle {
        var style = SwiftUIResolvedStyle()
        style.issues.append(RenderIssue(property: "node", text: kind, reason: "renderer requires dui expand output", unrenderable: true))
        return style
    }

    private func unsupportedStyle(_ unsupported: UnsupportedNode) -> SwiftUIResolvedStyle {
        var style = SwiftUIResolvedStyle()
        style.issues.append(RenderIssue(property: unsupported.nodeKind, text: unsupported.id, reason: "unsupported node kind", unrenderable: true))
        return style
    }

    private func leafPlaceholder(_ text: String, style: SwiftUIResolvedStyle) -> AnyView {
        AnyView(
            SwiftUIPlaceholderBox(reason: text)
                .overlay(alignment: .topLeading) { issueOverlay(style) }
                .layoutValue(key: DuiChildLayoutKey.self, value: DuiChildLayoutInfo(style: style, intrinsic: true))
        )
    }

    private func elementView(id: String, tag: String, style declarations: [StyleDeclaration], unresolvedStyle: [UnresolvedStyle], children: [ModelNode], parent: SwiftUIResolvedStyle) -> AnyView {
        var style = resolver.resolvedStyle(declarations: declarations, unresolvedStyle: unresolvedStyle, parent: parent)
        style = annotateUnrenderable(style: style, tag: tag)
        let childParent = style.withoutIssues
        let content = elementChildren(children, parent: childParent)
        let visual = boxVisual(style)
        let view = DuiElementLayout(style: style, resolver: resolver) {
            content
        }
        .background(SwiftUIBoxPaint(visual: visual))
        .clipForOverflow(style: style, radii: visual.radii)
        .shadowForModel(style: style)
        .overlay(alignment: .topLeading) { issueOverlay(style) }
        .accessibilityElement(children: .contain)
        .accessibilityIdentifier(id)
        .layoutValue(key: DuiChildLayoutKey.self, value: DuiChildLayoutInfo(style: style, intrinsic: false))
        return AnyView(view)
    }

    private func elementChildren(_ children: [ModelNode], parent: SwiftUIResolvedStyle) -> AnyView {
        let rendered = children.map { nodeView($0, parent: parent) }
        return AnyView(ForEach(Array(rendered.enumerated()), id: \.offset) { _, view in view })
    }

    private func fragmentChildren(_ children: [ModelNode], parent: SwiftUIResolvedStyle) -> AnyView {
        elementChildren(children, parent: parent)
    }

    private func textView(_ text: TextNode, parent: SwiftUIResolvedStyle) -> AnyView {
        var parts: [String] = []
        var issues: [RenderIssue] = []
        for part in text.parts {
            switch part {
            case .literal(.string(let value)): parts.append(value)
            case .literal(.number(let value)): parts.append(String(value))
            case .literal(.bool(let value)): parts.append(value ? "true" : "false")
            case .undefined, .literal(.null): break
            case .opaque(let syntax):
                parts.append("[\(syntax)]")
                issues.append(RenderIssue(property: "text", text: syntax, reason: "text expression did not expand to a string", unrenderable: false))
            default:
                parts.append("[unresolved expression]")
                issues.append(RenderIssue(property: "text", text: "expression", reason: "text expression did not expand to a string", unrenderable: false))
            }
        }
        var style = SwiftUIResolvedStyle()
        style.values = parent.values.filter { SwiftUIStyleResolver.inheritedProperties.contains($0.key) }
        style.issues = issues
        let font = swiftUIFontSpec(style: style, resolver: resolver, containerWidth: viewportWidth, containerHeight: viewportHeight)
        let foreground = style.color("color").map(swiftUIColor) ?? Color.primary
        let spacing = resolver.scalar(style.values["letterSpacing"], axis: .font, fontSize: font.size, containerWidth: viewportWidth, containerHeight: viewportHeight) ?? 0
        let lineHeight = resolver.scalar(style.values["lineHeight"], axis: .font, fontSize: font.size, containerWidth: viewportWidth, containerHeight: viewportHeight)
        let lineSpacing = resolver.scalar(style.values["lineSpacing"], axis: .font, fontSize: font.size, containerWidth: viewportWidth, containerHeight: viewportHeight) ?? max(0, (lineHeight ?? font.naturalLineHeight) - font.naturalLineHeight)
        let alignment: TextAlignment = switch style.keyword("textAlign", default: "start") {
        case "center": .center
        case "right", "end": .trailing
        default: .leading
        }
        let joined = parts.joined()
        let view = Text(joined)
            .font(font.font)
            .italic(font.italic)
            .kerning(spacing)
            .lineSpacing(lineSpacing)
            .multilineTextAlignment(alignment)
            .foregroundStyle(foreground)
            .lineLimit(style.keyword("whiteSpace", default: "normal") == "nowrap" ? 1 : nil)
        return AnyView(
            view
                .overlay(alignment: .topLeading) { issueOverlay(style) }
                .layoutValue(key: DuiChildLayoutKey.self, value: DuiChildLayoutInfo(style: style, intrinsic: true))
        )
    }

    @ViewBuilder
    private func issueOverlay(_ style: SwiftUIResolvedStyle) -> some View {
        if !style.issues.isEmpty {
            SwiftUIUnresolvedBadge(count: style.issues.count, details: style.issues.map(\.detail).joined(separator: "\n"))
                .offset(x: -2, y: -2)
        }
    }

    private func scalar(_ style: SwiftUIResolvedStyle, _ property: String, axis: SwiftUILengthAxis, fallback: String? = nil) -> Double? {
        resolver.scalar(style.values[property], axis: axis, fontSize: 16, containerWidth: viewportWidth, containerHeight: viewportHeight)
            ?? fallback.flatMap { resolver.scalar(style.values[$0], axis: axis, fontSize: 16, containerWidth: viewportWidth, containerHeight: viewportHeight) }
    }

    private func boxVisual(_ style: SwiftUIResolvedStyle) -> SwiftUIBoxVisual {
        var visual = SwiftUIBoxVisual(fill: style.color("background"))
        func corner(_ name: String) -> Double {
            scalar(style, name, axis: .horizontal, fallback: "radius") ?? 0
        }
        visual.radii = CornerRadii()
        visual.radii.topLeft = corner("borderTopLeftRadius")
        visual.radii.topRight = corner("borderTopRightRadius")
        visual.radii.bottomRight = corner("borderBottomRightRadius")
        visual.radii.bottomLeft = corner("borderBottomLeftRadius")
        func edgeWidth(_ edge: String) -> Double { scalar(style, "border\(edge)Width", axis: .horizontal, fallback: "borderWidth") ?? 0 }
        func edgeColor(_ edge: String) -> RGBAColor {
            if case .color(let hex) = style.values["border\(edge)Color"] ?? style.values["borderColor"] { return RGBAColor(hex: hex) ?? RGBAColor(red: 0, green: 0, blue: 0, alpha: 1) }
            return RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
        }
        func edgeStyle(_ edge: String) -> String {
            if case .keyword(let value) = style.values["border\(edge)Style"] ?? style.values["borderStyle"] { return value }
            return "solid"
        }
        visual.borders = BorderEdges(
            top: BorderEdge(width: edgeWidth("Top"), color: edgeColor("Top"), style: edgeStyle("Top")),
            right: BorderEdge(width: edgeWidth("Right"), color: edgeColor("Right"), style: edgeStyle("Right")),
            bottom: BorderEdge(width: edgeWidth("Bottom"), color: edgeColor("Bottom"), style: edgeStyle("Bottom")),
            left: BorderEdge(width: edgeWidth("Left"), color: edgeColor("Left"), style: edgeStyle("Left"))
        )
        visual.dotColor = style.color("dotColor")
        visual.dotRadius = scalar(style, "dotRadius", axis: .horizontal) ?? 1
        visual.tileWidth = scalar(style, "tileWidth", axis: .horizontal) ?? 8
        visual.tileHeight = scalar(style, "tileHeight", axis: .vertical) ?? 8
        return visual
    }

    private func annotateUnrenderable(style input: SwiftUIResolvedStyle, tag: String) -> SwiftUIResolvedStyle {
        var style = input
        func add(_ property: String, _ text: String, _ reason: String) {
            guard !style.issues.contains(where: { $0.property == property && $0.text == text && $0.unrenderable }) else { return }
            style.issues.append(RenderIssue(property: property, text: text, reason: reason, unrenderable: true))
        }
        let display = style.keyword("display", default: "block")
        if !["block", "flex", "inline-flex", "none"].contains(display) {
            add("display", display, "SwiftUI has no native \(display) layout")
        }
        if style.keyword("wrap", default: "nowrap") != "nowrap" {
            add("wrap", style.keyword("wrap", default: ""), "SwiftUI Layout wrapping is not implemented")
        }
        for property in ["overflowX", "overflowY"] where ["scroll", "auto"].contains(style.keyword(property, default: "visible")) {
            add(property, style.keyword(property, default: ""), "SwiftUI ScrollView cannot be inferred without changing document structure")
        }
        let position = style.keyword("position", default: "static")
        if position == "sticky" || position == "fixed" {
            add("position", position, "SwiftUI has no document-scroll fixed or sticky positioning")
        }
        if style.has("transform") { add("transform", "transform", "SwiftUI effects cannot preserve mixed 2D/3D transform order") }
        if style.has("backdropBlur") { add("backdropBlur", "backdropBlur", "SwiftUI has no per-element backdrop blur compositing API") }
        if style.has("writingDirection") { add("writingDirection", style.keyword("writingDirection", default: ""), "SwiftUI layout direction is environment-driven, not element-local") }
        if tag == "img" || tag == "image" { add("content", tag, "image resource loading is outside the model renderer") }
        return style
    }
}

private extension SwiftUIResolvedStyle {
    var withoutIssues: SwiftUIResolvedStyle {
        SwiftUIResolvedStyle(values: values, issues: [])
    }
}

private extension View {
    @ViewBuilder
    func clipForOverflow(style: SwiftUIResolvedStyle, radii: CornerRadii) -> some View {
        let hidden = style.keyword("overflowX", default: "visible") != "visible" || style.keyword("overflowY", default: "visible") != "visible"
        if hidden {
            self.clipShape(DuiRoundedShape(radii: radii))
        } else {
            self
        }
    }

    @ViewBuilder
    func shadowForModel(style: SwiftUIResolvedStyle) -> some View {
        if case .color(let hex) = style.values["shadowColor"], let color = RGBAColor(hex: hex),
           case .length(let xLength) = style.values["shadowX"],
           case .length(let yLength) = style.values["shadowY"] {
            let blur = (style.values["shadowBlur"].flatMap { value -> Double? in
                if case .length(let length) = value { return length.value }
                return nil
            }) ?? 0
            self.shadow(color: swiftUIColor(color), radius: max(0, blur / 2), x: xLength.value, y: yLength.value)
        } else {
            self
        }
    }
}

private struct DuiRoundedShape: Shape {
    let radii: CornerRadii
    func path(in rect: CGRect) -> Path { duiRoundedPath(rect: rect, radii: radii) }
}
