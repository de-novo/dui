import Foundation
import SwiftUI

public struct DuiFrameBox: Codable, Equatable {
    public let id: String
    public let x: Double
    public let y: Double
    public let width: Double
    public let height: Double
}

/// Opt-in frame collector used only by renderer-consistency evidence. It is absent from the
/// default initializer and the preference reporter is a size-preserving background.
public final class DuiFrameStore: @unchecked Sendable {
    private let lock = NSLock()
    private var frames: [String: CGRect] = [:]

    public init() {}

    func update(_ frames: [String: CGRect]) {
        lock.lock()
        self.frames.merge(frames) { _, new in new }
        lock.unlock()
    }

    func clear() {
        lock.lock()
        frames.removeAll()
        lock.unlock()
    }

    public func snapshot() -> [DuiFrameBox] {
        lock.lock()
        let copy = frames
        lock.unlock()
        return copy.keys.sorted().map { id in
            let frame = copy[id] ?? .zero
            return DuiFrameBox(id: id, x: frame.minX, y: frame.minY, width: frame.width, height: frame.height)
        }
    }
}

private struct DuiFramePreferenceKey: PreferenceKey {
    static let defaultValue: [String: CGRect] = [:]
    static func reduce(value: inout [String: CGRect], nextValue: () -> [String: CGRect]) {
        value.merge(nextValue(), uniquingKeysWith: { _, new in new })
    }
}

private struct RenderedNode {
    var id: String
    var view: AnyView
    var style: SwiftUIResolvedStyle
    var intrinsic: Bool
}

private struct PlacementContext {
    var suppressMargins = false
    var suppressPositionOffsets = false
    var stretchHorizontal = false
    var stretchVertical = false
    var fillWidthProposal = false
    var fillHeightProposal = false
    var containerWidth: Double? = nil
    var containerHeight: Double? = nil
}

public struct SwiftUINativeModelView: View {
    let model: SourceModel
    let viewportWidth: Double
    let viewportHeight: Double
    let environment: RenderEnvironment
    let resolver: SwiftUIStyleResolver
    let rootFontSizeProven: Bool
    let documentParent: SwiftUIResolvedStyle
    let unresolvedLabels: Bool
    let frameStore: DuiFrameStore?

    public init(model: SourceModel, environment: RenderEnvironment, unresolvedLabels: Bool = true, frameStore: DuiFrameStore? = nil) {
        self.model = model
        self.environment = environment
        self.viewportWidth = environment.viewportWidth
        self.viewportHeight = environment.viewportHeight
        self.unresolvedLabels = unresolvedLabels
        self.frameStore = frameStore
        let baseResolver = SwiftUIStyleResolver(model: model, environment: environment)
        let expandedRootSize = model.documentStyle?.rootFontSize
        let rootSize = expandedRootSize?.unit == "px" && (expandedRootSize?.value ?? 0) > 0
            ? expandedRootSize?.value ?? 16
            : 16
        rootFontSizeProven = expandedRootSize?.unit == "px" && (expandedRootSize?.value ?? 0) > 0
        let resolver = baseResolver.withRootFontSize(rootSize)
        self.resolver = resolver
        let root = resolver.documentStyle(model.documentStyle?.root)
        let body = resolver.documentStyle(model.documentStyle?.body)
        var parent = root
        for (key, value) in body.values { parent.values[key] = value }
        parent.issues.append(contentsOf: body.issues)
        documentParent = parent
    }

    public init(model: SourceModel, viewportWidth: Double, viewportHeight: Double, unresolvedLabels: Bool = true, frameStore: DuiFrameStore? = nil) {
        self.init(
            model: model,
            environment: RenderEnvironment(viewportWidth: viewportWidth, viewportHeight: viewportHeight),
            unresolvedLabels: unresolvedLabels,
            frameStore: frameStore
        )
    }

    public var body: some View {
        let rootComponent = model.components.first
        var rootPlacement = PlacementContext()
        rootPlacement.containerWidth = viewportWidth
        rootPlacement.containerHeight = viewportHeight
        return ZStack(alignment: .topLeading) {
            canvasColor(rootComponent).map(swiftUIColor) ?? Color.white
            if let rootComponent {
                nodeView(rootComponent.root, parent: documentParent, placement: rootPlacement, parentFontSize: documentFontSize)?
                    .view
                    .frame(maxWidth: .infinity, alignment: .topLeading)
            } else {
                SwiftUIPlaceholderBox(reason: "unrenderable: model has no root component")
            }
            if !rootFallbackDetails.isEmpty {
                Rectangle()
                    .stroke(swiftUIColor(RGBAColor(hex: "#d97706")!), style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
                    .allowsHitTesting(false)
                if unresolvedLabels {
                    SwiftUIUnresolvedBadge(
                        count: rootFallbackDetails.count,
                        details: rootFallbackDetails.joined(separator: "\n")
                    )
                    .fixedSize()
                    .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: .topTrailing)
                    .offset(x: 4, y: -2)
                    .allowsHitTesting(false)
                }
            }
        }
        .frame(width: viewportWidth, height: viewportHeight, alignment: .topLeading)
        .clipped()
        .coordinateSpace(name: "dui-swiftui-root")
        .onPreferenceChange(DuiFramePreferenceKey.self) { frameStore?.update($0) }
    }

    private var rootFallbackDetails: [String] {
        var details: [String] = []
        if environment.colorSchemeUnproven {
            details.append("unresolved: colorScheme: document color scheme - Document color scheme is unproven; using the visible light fallback")
        }
        if !rootFontSizeProven {
            details.append("unresolved: rootFontSize: document root font size - Document root font size is unproven; using the visible 16px fallback")
        }
        return details
    }

    private var documentFontSize: Double {
        resolver.scalar(
            documentParent.values["fontSize"],
            axis: .font,
            fontSize: resolver.rootFontSize,
            containerWidth: viewportWidth,
            containerHeight: viewportHeight
        ) ?? resolver.rootFontSize
    }

    private func canvasColor(_ component: Component?) -> RGBAColor? {
        func color(_ style: SwiftUIResolvedStyle) -> RGBAColor? { style.color("background") }
        let rootDocument = resolver.documentStyle(model.documentStyle?.root)
        let bodyDocument = resolver.documentStyle(model.documentStyle?.body)
        if let color = color(rootDocument), !transparent(color) { return color }
        if let color = color(bodyDocument), !transparent(color) { return color }
        if case .element(let element) = component?.root {
            let style = styleForElement(element, parent: documentParent)
            if let color = color(style), !transparent(color) { return color }
        }
        return nil
    }

    // MARK: Model expansion boundary

    private func nodeView(_ node: ModelNode, parent: SwiftUIResolvedStyle, placement: PlacementContext, parentFontSize: Double) -> RenderedNode? {
        switch node {
        case .element(let element):
            if let module = element.module {
                var placeholderStyle = SwiftUIResolvedStyle()
                placeholderStyle.issues.append(RenderIssue(property: "element", text: element.tag, reason: "external package component from \(module) has no expanded platform implementation", unrenderable: true))
                let rendered = AnyView(SwiftUIPlaceholderBox(reason: "unrenderable: \(element.tag)", subject: element.tag, dark: environment.colorScheme == "dark", fillsWidth: placement.stretchHorizontal || placement.fillWidthProposal, fillsHeight: placement.stretchVertical || placement.fillHeightProposal).duiFrameReporter(id: element.id))
                return attachLayoutInfo(rendered, id: element.id, style: placeholderStyle, intrinsic: true)
            }
            let style = styleForElement(element, parent: parent)
            guard style.keyword("display", default: "") != "none" else { return nil }
            let rendered = elementView(element, style: style, parent: parent, placement: placement, parentFontSize: parentFontSize)
            return attachLayoutInfo(rendered, id: element.id, style: style, intrinsic: false)
        case .layer(let layer):
            let style = styleForLayer(layer, parent: parent)
            guard style.keyword("display", default: "") != "none" else { return nil }
            let rendered = elementView(
                id: layer.id,
                tag: "layer",
                props: [:],
                declarations: layer.style,
                unresolvedStyle: [],
                children: layer.children,
                style: style,
                parent: parent,
                placement: placement,
                parentFontSize: parentFontSize
            )
            return attachLayoutInfo(rendered, id: layer.id, style: style, intrinsic: false)
        case .text(let text):
            let rendered = AnyView(textView(text, parent: parent, parentFontSize: parentFontSize).duiFrameReporter(id: text.id))
            return attachLayoutInfo(rendered, id: text.id, style: inheritedOnly(parent), intrinsic: true)
        case .fragment(let fragment):
            // Expansion flattens ordinary fragments. If one survives it has no box of its
            // own; keep its children together rather than inventing style or layout facts.
            let children = fragment.children.compactMap {
                nodeView($0, parent: parent, placement: placement, parentFontSize: parentFontSize)
            }
            let content = VStack(alignment: .leading, spacing: 0) {
                ForEach(Array(children.enumerated()), id: \.offset) { _, child in child.view }
            }
            return attachLayoutInfo(AnyView(content), id: fragment.id, style: SwiftUIResolvedStyle(), intrinsic: false)
        case .placeholder(let placeholder):
            let rendered = AnyView(SwiftUIPlaceholderBox(reason: placeholder.reason, subject: placeholder.subject ?? "placeholder", dark: environment.colorScheme == "dark", fillsWidth: placement.stretchHorizontal || placement.fillWidthProposal, fillsHeight: placement.stretchVertical || placement.fillHeightProposal).duiFrameReporter(id: placeholder.id))
            return attachLayoutInfo(rendered, id: placeholder.id, style: SwiftUIResolvedStyle(), intrinsic: true)
        case .unsupported(let unsupported):
            var style = SwiftUIResolvedStyle()
            style.issues.append(RenderIssue(property: unsupported.nodeKind, text: unsupported.id, reason: "unsupported node kind in expanded input", unrenderable: true))
            let rendered = AnyView(SwiftUIPlaceholderBox(reason: "unrenderable: \(unsupported.nodeKind)", subject: "unrenderable", dark: environment.colorScheme == "dark", fillsWidth: placement.stretchHorizontal || placement.fillWidthProposal, fillsHeight: placement.stretchVertical || placement.fillHeightProposal))
            return attachLayoutInfo(rendered, id: unsupported.id, style: style, intrinsic: true)
        }
    }

    private func attachLayoutInfo(_ view: AnyView, id: String, style: SwiftUIResolvedStyle, intrinsic: Bool) -> RenderedNode {
        RenderedNode(
            id: id,
            view: AnyView(view.layoutValue(key: DuiChildLayoutKey.self, value: DuiChildLayoutInfo(style: style, intrinsic: intrinsic))),
            style: style,
            intrinsic: intrinsic
        )
    }

    private func inheritedOnly(_ parent: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
        SwiftUIResolvedStyle(values: parent.values.filter { SwiftUIStyleResolver.inheritedProperties.contains($0.key) }, issues: [])
    }

    // MARK: Style computation

    private func styleForLayer(_ layer: LayerNode, parent: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
        applyingMotion(style: annotateUnrenderable(style: resolver.resolvedStyle(declarations: layer.style, parent: parent), tag: "layer"), id: layer.id)
    }

    private func styleForElement(_ element: ElementNode, parent: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
        applyingMotion(style: styleForElementLike(tag: element.tag, role: element.role, props: element.props, declarations: element.style, unresolvedStyle: element.unresolvedStyle, parent: parent), id: element.id)
    }

    private func applyingMotion(style input: SwiftUIResolvedStyle, id: String) -> SwiftUIResolvedStyle {
        var style = input
        for motion in model.motion where motion.target == id {
            guard let value = activeMotionValue(motion, resolver: resolver, fontSize: resolver.rootFontSize) else { continue }
            style.values[motion.property] = value
            style.declared.insert(motion.property)
        }
        return style
    }

    private func styleForElementLike(tag: String, role: String?, props: [String: Expr], declarations: [StyleDeclaration], unresolvedStyle: [UnresolvedStyle], parent: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
        let resolved = resolver.resolvedStyle(
            declarations: displayClassDeclarations(props: props) + declarations,
            unresolvedStyle: unresolvedStyle,
            parent: parent
        )
        return annotateUnrenderable(style: applyingUserAgentDefaults(style: resolved, tag: tag, role: role), tag: tag)
    }

    /// Encoded user-agent defaults, limited to the HTML link rules shared with the other
    /// renderers: WHATWG HTML Rendering §15.3.4 gives `:link { color: LinkText }` and
    /// `:any-link { text-decoration: underline }`. The light-scheme system LinkText used by
    /// the web reference is `#0000ee`. These are cascade values, so a resolved author
    /// declaration (including `inherit`) wins, while an unresolved declaration does not.
    private func applyingUserAgentDefaults(style input: SwiftUIResolvedStyle, tag: String, role: String?) -> SwiftUIResolvedStyle {
        swiftUIApplyUserAgentDefaults(style: input, tag: tag, role: role)
    }

    private func displayClassDeclarations(props: [String: Expr]) -> [StyleDeclaration] {
        guard let document = model.documentStyle else { return [] }
        let names = Set(classNames(props: props))
        guard !names.isEmpty else { return [] }
        var rows = document.displayClasses["*"] ?? []
        if let component = model.components.first {
            rows.append(contentsOf: document.displayClasses[component.id] ?? [])
        }
        return rows.compactMap { row in
            names.contains(row.className) ? row.declaration : nil
        }
    }

    private func classNames(props: [String: Expr]) -> [String] {
        func strings(_ value: JSONValue) -> [String] {
            switch value {
            case .string(let value): return value.split(whereSeparator: { $0 == " " || $0 == "\n" || $0 == "\t" }).map(String.init)
            case .array(let values): return values.flatMap(strings)
            default: return []
            }
        }
        for key in ["className", "class"] {
            if case .literal(let value)? = props[key] { return strings(value) }
        }
        return []
    }

    private func presentationRole(tag: String, props: [String: Expr]) -> String? {
        if tag.lowercased() == "a" { return "link" }
        if tag.lowercased() == "input" { return "textField" }
        if tag.lowercased() == "button" { return "button" }
        if tag.lowercased() == "img" || tag.lowercased() == "image" { return "image" }
        return nil
    }

    private func literalString(_ expr: Expr?) -> String? {
        guard case .literal(.string(let value))? = expr else { return nil }
        return value
    }

    private func literalBool(_ expr: Expr?) -> Bool {
        guard case .literal(.bool(let value))? = expr else { return false }
        return value
    }

    private func controlChildren(tag: String, props: [String: Expr], children: [ModelNode]) -> [ModelNode] {
        let lowered = tag.lowercased()
        if lowered == "select" {
            let options = children.compactMap { child -> ElementNode? in
                guard case .element(let element) = child, element.tag.lowercased() == "option" else { return nil }
                return element
            }
            let selected = options.first(where: { literalBool($0.props["selected"]) }) ?? options.first
            if let selected { return [.element(selected)] }
            return []
        }
        if lowered == "input" {
            let text = literalString(props["value"]).flatMap { $0.isEmpty ? nil : $0 }
                ?? literalString(props["placeholder"])
            guard let text, !text.isEmpty else { return [] }
            return [.text(TextNode(id: "control-value", parts: [.literal(.string(text))]))]
        }
        return children
    }

    // MARK: Elements

    private func elementView(_ element: ElementNode, style: SwiftUIResolvedStyle, parent: SwiftUIResolvedStyle, placement: PlacementContext, parentFontSize: Double) -> AnyView {
        elementView(
            id: element.id,
            tag: element.tag,
            props: element.props,
            declarations: element.style,
            unresolvedStyle: element.unresolvedStyle,
            children: element.children,
            style: style,
            parent: parent,
            placement: placement,
            parentFontSize: parentFontSize
        )
    }

    private func elementView(
        id: String,
        tag: String,
        props: [String: Expr],
        declarations: [StyleDeclaration],
        unresolvedStyle: [UnresolvedStyle],
        children: [ModelNode],
        style inputStyle: SwiftUIResolvedStyle,
        parent: SwiftUIResolvedStyle,
        placement: PlacementContext,
        parentFontSize: Double
    ) -> AnyView {
        var style = inputStyle
        let childParent = style.withoutIssues
        let fontSize = resolver.scalar(
            style.values["fontSize"],
            axis: .font,
            fontSize: parentFontSize,
            containerWidth: viewportWidth,
            containerHeight: viewportHeight
        ) ?? parentFontSize

        let layoutChildren = controlChildren(tag: tag, props: props, children: children)
        let childPresentations: [(node: ModelNode, style: SwiftUIResolvedStyle)] = layoutChildren.map { child in
            (child, presentationStyle(child, parent: childParent))
        }
        let separated = childPresentations.partitioned { presentation in
            let position = presentation.style.keyword("position", default: "static")
            return position == "absolute" || position == "fixed"
        }
        let custom = usesCustomFlexLayout(style: style, childStyles: separated.remainder.map(\.style), tag: tag)
        let direction = layoutDirection(style, tag: tag, role: presentationRole(tag: tag, props: props))
        let hasExplicitGridTracks: Bool = {
            guard direction == "grid",
                  let columnValue = style.values["gridTemplateColumns"], case .tracks(let columnTracks) = columnValue,
                  let rowValue = style.values["gridTemplateRows"], case .tracks(let rowTracks) = rowValue
            else { return false }
            return !columnTracks.isEmpty && !rowTracks.isEmpty
        }()
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        let inlineFlow = direction == "block" && separated.remainder.count > 1 && separated.remainder.allSatisfy { presentation in
            isInlinePresentation(presentation.node, style: presentation.style)
        }
        let normalChildren: [RenderedNode] = separated.remainder.compactMap { child in
            var childPlacement = PlacementContext()
            let selfJustify = child.style.keyword("justifySelf", default: "auto")
            let effectiveJustify = selfJustify == "auto" ? containerJustify : selfJustify
            let selfAlign = child.style.keyword("alignSelf", default: "auto")
            let effectiveAlign = selfAlign == "auto" ? containerAlign : selfAlign
            childPlacement.suppressMargins = custom
            if direction == "grid" {
                childPlacement.stretchHorizontal = effectiveJustify == "stretch"
                childPlacement.stretchVertical = hasExplicitGridTracks && effectiveAlign == "stretch"
            } else {
                childPlacement.stretchHorizontal = !horizontalLayout(direction) && effectiveAlign == "stretch" && (!custom || !child.style.has("width"))
                childPlacement.stretchVertical = horizontalLayout(direction) && effectiveAlign == "stretch" && (!custom || !child.style.has("height"))
            }
            childPlacement.fillWidthProposal = custom && direction == "row"
            childPlacement.fillHeightProposal = custom && direction == "column"
            let ownWidth = scalar(style, "width", axis: .horizontal, fontSize: fontSize) ?? placement.containerWidth
            let ownHeight = scalar(style, "height", axis: .vertical, fontSize: fontSize) ?? placement.containerHeight
            childPlacement.containerWidth = ownWidth
            childPlacement.containerHeight = ownHeight
            return nodeView(child.node, parent: childParent, placement: childPlacement, parentFontSize: fontSize)
        }
        let absoluteChildren: [RenderedNode] = separated.matches.compactMap { child in
            var childPlacement = PlacementContext()
            childPlacement.suppressPositionOffsets = true
            childPlacement.containerWidth = scalar(style, "width", axis: .horizontal, fontSize: fontSize) ?? placement.containerWidth
            childPlacement.containerHeight = scalar(style, "height", axis: .vertical, fontSize: fontSize) ?? placement.containerHeight
            return nodeView(child.node, parent: childParent, placement: childPlacement, parentFontSize: fontSize)
        }

        var content: AnyView
        if tag.lowercased() == "svg" {
            let intrinsicSVGWidth = scalar(style, "width", axis: .horizontal, fontSize: fontSize)
            let intrinsicSVGHeight = scalar(style, "height", axis: .vertical, fontSize: fontSize)
            let document = DuiSVGDocument(
                tag: tag,
                props: props,
                children: children,
                intrinsicWidth: intrinsicSVGWidth,
                intrinsicHeight: intrinsicSVGHeight,
                currentColor: style.color("color")
            )
            for reason in document.unsupported {
                style.issues.append(RenderIssue(property: "svg", text: reason, reason: reason, unrenderable: true))
            }
            content = AnyView(SwiftUISVGContent(document: document, frameStore: frameStore))
        } else {
            content = containerView(
                direction: direction,
                style: style,
                children: normalChildren,
                custom: custom,
                inlineFlow: inlineFlow,
                fontSize: fontSize
            )
        }
        if scrollAxes(style) != [] {
            content = AnyView(ScrollView(scrollAxes(style)) { content })
        }

        var visual = boxVisual(style, fontSize: fontSize)
        let padding = edgeInsets(style: style, prefix: "padding", fontSize: fontSize, containerWidth: placement.containerWidth)
        visual.paddingInsets = padding
        let border = borderInsets(visual)
        var view = AnyView(content
            .padding(padding)
            .padding(border))

        var sizingPlacement = placement
        if tag.lowercased() == "svg" {
            sizingPlacement.stretchHorizontal = false
            sizingPlacement.stretchVertical = false
            sizingPlacement.fillWidthProposal = false
            sizingPlacement.fillHeightProposal = false
            sizingPlacement.containerWidth = nil
            sizingPlacement.containerHeight = nil
        }
        view = applySizing(view, style: style, visual: visual, padding: padding, border: border, fontSize: fontSize, placement: sizingPlacement, tag: tag)
        // Paint after sizing so an explicit or fill frame is part of the box being painted.
        // The border-width padding above reserves the edge inset inside that painted box.
        view = AnyView(view.background(SwiftUIBoxPaint(visual: visual, resolver: resolver, fontSize: fontSize)))

        if clipsOverflow(style) {
            view = AnyView(view.clipShape(DuiRoundedShape(radii: visual.radii)))
        }

        if !absoluteChildren.isEmpty {
            view = AnyView(view.overlay(alignment: .topLeading) {
                absoluteOverlay(absoluteChildren, fontSize: fontSize)
            })
        }

        view = AnyView(view.duiFrameReporter(id: id))
        if !placement.suppressMargins {
            view = AnyView(view.padding(edgeInsets(style: style, prefix: "margin", fontSize: fontSize, containerWidth: placement.containerWidth)))
        }
        if !placement.suppressPositionOffsets, style.keyword("position", default: "static") == "relative" {
            let x = (scalar(style, "left", axis: .horizontal, fontSize: fontSize) ?? 0) - (scalar(style, "right", axis: .horizontal, fontSize: fontSize) ?? 0)
            let y = (scalar(style, "top", axis: .vertical, fontSize: fontSize) ?? 0) - (scalar(style, "bottom", axis: .vertical, fontSize: fontSize) ?? 0)
            if x != 0 || y != 0 { view = AnyView(view.offset(x: x, y: y)) }
        }
        if style.has("opacity") {
            view = AnyView(view.opacity(max(0, min(1, style.number("opacity", default: 1)))))
        }
        if style.has("zIndex") {
            view = AnyView(view.zIndex(style.number("zIndex", default: 0)))
        }
        if let transform = style.values["transform"], case .transforms(let operations) = transform,
           operations.count == 1, case .scale(let x, let y) = operations[0] {
            view = AnyView(view.scaleEffect(x: x, y: y))
        }
        if let direction = style.optionalKeyword("writingDirection") {
            view = AnyView(view.environment(\.layoutDirection, direction == "rtl" ? .rightToLeft : .leftToRight))
        }
        view = AnyView(view
            .shadowForModel(style: style, resolver: resolver, fontSize: fontSize, containerWidth: viewportWidth, containerHeight: viewportHeight)
            .duiUnresolvedOverlay(style: style, enabled: unresolvedLabels)
            .accessibilityElement(children: .contain)
            .accessibilityIdentifier(id)
        )
        return AnyView(view)
    }

    private func presentationStyle(_ node: ModelNode, parent: SwiftUIResolvedStyle) -> SwiftUIResolvedStyle {
        switch node {
        case .element(let element): return styleForElement(element, parent: parent)
        case .layer(let layer): return styleForLayer(layer, parent: parent)
        default: return SwiftUIResolvedStyle()
        }
    }

    private func horizontalLayout(_ direction: String) -> Bool { direction == "row" }

    /// Limited HTML user-agent display defaults. These are cascade values used only when
    /// the model has no display declaration; they are not author facts invented by the renderer.
    private func userAgentDisplay(tag: String, role: String?) -> String {
        if role == "text" || role == "link" { return "inline" }
        if role == "button" || role == "textField" || role == "image" { return "inline-block" }
        switch tag.lowercased() {
        case "a", "abbr", "b", "bdi", "bdo", "br", "cite", "code", "data", "dfn", "em", "i", "kbd", "label", "mark", "q", "rp", "rt", "ruby", "s", "samp", "small", "span", "strong", "sub", "sup", "time", "u", "var", "wbr", "option":
            return "inline"
        case "input", "select", "textarea", "button", "img", "svg":
            return "inline-block"
        default:
            return "block"
        }
    }

    private func effectiveDisplay(_ style: SwiftUIResolvedStyle, tag: String, role: String? = nil) -> String {
        style.optionalKeyword("display") ?? userAgentDisplay(tag: tag, role: role)
    }

    private func layoutDirection(_ style: SwiftUIResolvedStyle, tag: String, role: String? = nil) -> String {
        if let direction = style.optionalKeyword("direction") {
            switch direction {
            case "row", "column", "overlay": return direction
            case "row-reverse": return "row"
            case "column-reverse": return "column"
            default: break
            }
        }
        let display = effectiveDisplay(style, tag: tag, role: role)
        if display == "flex" || display == "inline-flex" { return "row" }
        if display == "grid" || display == "inline-grid" { return "grid" }
        return "block"
    }

    private func usesCustomFlexLayout(style: SwiftUIResolvedStyle, childStyles: [SwiftUIResolvedStyle], tag: String) -> Bool {
        let direction = layoutDirection(style, tag: tag)
        guard direction == "row" || direction == "column" else { return false }
        if style.keyword("wrap", default: "nowrap") == "wrap" { return true }
        if style.has("alignContent") || childStyles.contains(where: { $0.has("alignSelf") }) { return true }
        return childStyles.contains { child in
            child.number("grow", default: 0) != 0
                || child.number("shrink", default: 1) != 1
                || child.has("flexBasis")
        }
    }

    private func isInlinePresentation(_ node: ModelNode, style: SwiftUIResolvedStyle) -> Bool {
        switch node {
        case .text, .placeholder:
            return true
        case .element(let element):
            return ["inline", "inline-block", "inline-flex"].contains(effectiveDisplay(style, tag: element.tag, role: element.role))
        case .layer:
            return false
        case .fragment(let fragment):
            return fragment.children.allSatisfy { isInlinePresentation($0, style: presentationStyle($0, parent: style)) }
        case .unsupported:
            return true
        }
    }

    // MARK: Native containers

    private func containerView(direction: String, style: SwiftUIResolvedStyle, children: [RenderedNode], custom: Bool, inlineFlow: Bool, fontSize: Double) -> AnyView {
        let ordered = children.enumerated().sorted { lhs, rhs in
            let a = lhs.element.style.number("order", default: 0)
            let b = rhs.element.style.number("order", default: 0)
            return a == b ? lhs.offset < rhs.offset : a < b
        }.map(\.element)
        if custom, direction == "row" || direction == "column" {
            return AnyView(DuiFlexLayout(horizontal: direction == "row", wrapping: style.keyword("wrap", default: "nowrap") == "wrap", style: style, resolver: resolver) {
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, child in child.view }
            })
        }
        let rowGap = scalar(style, "rowGap", axis: .vertical, fontSize: fontSize) ?? scalar(style, "gap", axis: .vertical, fontSize: fontSize) ?? 0
        let columnGap = scalar(style, "columnGap", axis: .horizontal, fontSize: fontSize) ?? scalar(style, "gap", axis: .horizontal, fontSize: fontSize) ?? 0
        if inlineFlow {
            let horizontal: HorizontalAlignment = switch style.keyword("textAlign", default: "start") {
            case "center": .center
            case "right", "end": .trailing
            default: .leading
            }
            return AnyView(HStack(alignment: .firstTextBaseline, spacing: 0) {
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, child in
                    if child.style.has("width") || child.style.has("height") {
                        child.view
                    } else {
                        child.view.fixedSize(horizontal: true, vertical: true)
                    }
                }
            }.frame(maxWidth: .infinity, alignment: Alignment(horizontal: horizontal, vertical: .top)))
        }
        switch direction {
        case "row":
            let alignment: VerticalAlignment = switch style.keyword("alignItems", default: "stretch") {
            case "center": .center
            case "end": .bottom
            case "baseline": .firstTextBaseline
            default: .top
            }
            return AnyView(HStack(alignment: alignment, spacing: columnGap) {
                ForEach(Array(nativeFlowViews(ordered, style: style).enumerated()), id: \.offset) { _, view in view }
            })
        case "column", "block":
            let alignment: HorizontalAlignment = switch style.keyword("alignItems", default: "stretch") {
            case "center": .center
            case "end": .trailing
            default: .leading
            }
            return AnyView(VStack(alignment: alignment, spacing: rowGap) {
                ForEach(Array(nativeFlowViews(ordered, style: style).enumerated()), id: \.offset) { _, view in view }
            })
        case "overlay":
            return AnyView(ZStack(alignment: .topLeading) {
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, child in child.view.zIndex(child.style.number("zIndex", default: 0)) }
            })
        case "grid":
            if let explicit = explicitGridView(style: style, children: ordered, rowGap: rowGap, columnGap: columnGap, fontSize: fontSize) {
                return explicit
            }
            // Implicit/auto-flow CSS grids in expanded input have one column and apply
            // inline-axis placement per cell using justifyItems / justifySelf.
            return AnyView(VStack(alignment: .leading, spacing: rowGap) {
                ForEach(Array(gridAlignedViews(ordered, style: style).enumerated()), id: \.offset) { _, view in view }
            })
        default:
            return AnyView(VStack(alignment: .leading, spacing: rowGap) {
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, child in child.view }
            })
        }
    }

    private func gridTrackSizes(_ tracks: [GridTrack], available: Double, axis: SwiftUILengthAxis, fontSize: Double) -> [Double] {
        func lengthValue(_ length: Length) -> Double {
            resolver.resolveLength(length, axis: axis, fontSize: fontSize, containerWidth: viewportWidth, containerHeight: viewportHeight)
        }
        func trackMinimum(_ track: GridTrack) -> Double {
            switch track {
            case .length(let length): return lengthValue(length)
            case .fraction, .keyword: return 0
            case .minmax(let minTrack, _): return trackMinimum(minTrack)
            }
        }
        func weight(_ track: GridTrack) -> Double {
            switch track {
            case .fraction(let value): return value
            case .keyword(let keyword): return keyword == "auto" ? 1 : 0
            case .minmax(_, let maximum):
                if case .fraction(let value) = maximum { return value }
                if case .keyword(let keyword) = maximum, keyword == "auto" { return 1 }
                return 0
            case .length: return 0
            }
        }
        let minimums = tracks.map(trackMinimum)
        let weights = tracks.map(weight)
        let inflexible = zip(minimums, weights).filter { $0.1 == 0 }.map(\.0).reduce(0, +)
        let remaining = max(0, available - inflexible)
        let totalWeight = weights.reduce(0, +)
        return tracks.enumerated().map { index, track in
            if weights[index] > 0, totalWeight > 0 {
                return max(minimums[index], remaining * weights[index] / totalWeight)
            }
            return minimums[index]
        }
    }

    private func horizontalCellAlignment(_ keyword: String) -> HorizontalAlignment {
        switch keyword {
        case "center": return .center
        case "end": return .trailing
        default: return .leading
        }
    }

    private func verticalCellAlignment(_ keyword: String) -> VerticalAlignment {
        switch keyword {
        case "center": return .center
        case "end": return .bottom
        default: return .top
        }
    }

    private func gridAlignedViews(_ children: [RenderedNode], style: SwiftUIResolvedStyle) -> [AnyView] {
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        return children.map { child in
            let selfJustify = child.style.keyword("justifySelf", default: "auto")
            let effectiveJustify = selfJustify == "auto" ? containerJustify : selfJustify
            let selfAlign = child.style.keyword("alignSelf", default: "auto")
            let effectiveAlign = selfAlign == "auto" ? containerAlign : selfAlign
            let horizontal = horizontalCellAlignment(effectiveJustify)
            if children.count == 1, effectiveAlign == "center" || effectiveAlign == "end" {
                let vertical = verticalCellAlignment(effectiveAlign)
                return AnyView(child.view.frame(
                    maxWidth: .infinity,
                    maxHeight: .infinity,
                    alignment: Alignment(horizontal: horizontal, vertical: vertical)
                ))
            }
            return AnyView(child.view.frame(maxWidth: .infinity, alignment: Alignment(horizontal: horizontal, vertical: .top)))
        }
    }

    private func explicitGridView(style: SwiftUIResolvedStyle, children: [RenderedNode], rowGap: Double, columnGap: Double, fontSize: Double) -> AnyView? {
        guard let columnValue = style.values["gridTemplateColumns"], case .tracks(let columnTracks) = columnValue,
              let rowValue = style.values["gridTemplateRows"], case .tracks(let rowTracks) = rowValue,
              !columnTracks.isEmpty, !rowTracks.isEmpty else { return nil }
        let width = scalar(style, "width", axis: .horizontal, fontSize: fontSize) ?? viewportWidth
        let height = scalar(style, "height", axis: .vertical, fontSize: fontSize) ?? viewportHeight
        let columns = gridTrackSizes(columnTracks, available: width, axis: .horizontal, fontSize: fontSize)
        let rows = gridTrackSizes(rowTracks, available: height, axis: .vertical, fontSize: fontSize)
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        return AnyView(ZStack(alignment: .topLeading) {
            ForEach(Array(children.enumerated()), id: \.offset) { index, child in
                let column = index % columns.count
                let row = index / columns.count
                let x = columns.prefix(column).reduce(0, +) + Double(column) * columnGap
                let y = row < rows.count ? rows.prefix(row).reduce(0, +) + Double(row) * rowGap : 0
                let selfJustify = child.style.keyword("justifySelf", default: "auto")
                let effectiveJustify = selfJustify == "auto" ? containerJustify : selfJustify
                let selfAlign = child.style.keyword("alignSelf", default: "auto")
                let effectiveAlign = selfAlign == "auto" ? containerAlign : selfAlign
                let alignment = Alignment(
                    horizontal: horizontalCellAlignment(effectiveJustify),
                    vertical: verticalCellAlignment(effectiveAlign)
                )
                if row < rows.count {
                    child.view
                        .frame(width: columns[column], height: rows[row], alignment: alignment)
                        .offset(x: x, y: y)
                }
            }
        }.environment(\.layoutDirection, .leftToRight))
    }

    private func nativeFlowViews(_ children: [RenderedNode], style: SwiftUIResolvedStyle) -> [AnyView] {
        let justify = style.keyword("justifyContent", default: "start")
        guard justify != "start", !children.isEmpty else { return children.map(\.view) }
        func spacer() -> AnyView { AnyView(Spacer(minLength: 0)) }
        var out: [AnyView] = []
        switch justify {
        case "center":
            out.append(spacer())
            for child in children { out.append(child.view) }
            out.append(spacer())
        case "end":
            out.append(spacer())
            for child in children { out.append(child.view) }
        case "spaceBetween":
            for (index, child) in children.enumerated() {
                if index > 0 { out.append(spacer()) }
                out.append(child.view)
            }
        case "spaceAround", "spaceEvenly":
            for child in children {
                out.append(spacer())
                out.append(child.view)
            }
            out.append(spacer())
        default:
            return children.map(\.view)
        }
        return out
    }

    private func absoluteOverlay(_ children: [RenderedNode], fontSize: Double) -> some View {
        ZStack(alignment: .topLeading) {
            ForEach(Array(children.enumerated()), id: \.offset) { _, child in
                positionedOverlayChild(child, fontSize: fontSize)
            }
        }
    }

    private func positionedOverlayChild(_ child: RenderedNode, fontSize: Double) -> AnyView {
        let style = child.style
        let left = scalar(style, "left", axis: .horizontal, fontSize: fontSize)
        let right = scalar(style, "right", axis: .horizontal, fontSize: fontSize)
        let top = scalar(style, "top", axis: .vertical, fontSize: fontSize)
        let bottom = scalar(style, "bottom", axis: .vertical, fontSize: fontSize)
        let horizontal: HorizontalAlignment = right != nil && left == nil ? .trailing : .leading
        let vertical: VerticalAlignment = bottom != nil && top == nil ? .bottom : .top
        return AnyView(
            child.view
                .padding(EdgeInsets(
                    top: top ?? 0,
                    leading: left ?? 0,
                    bottom: bottom ?? 0,
                    trailing: right ?? 0
                ))
                .frame(maxWidth: .infinity, maxHeight: .infinity, alignment: Alignment(horizontal: horizontal, vertical: vertical))
                .environment(\.layoutDirection, .leftToRight)
                .zIndex(style.number("zIndex", default: 0))
        )
    }

    // MARK: Dimensions, paint and effects

    private func scalar(_ style: SwiftUIResolvedStyle, _ property: String, axis: SwiftUILengthAxis, fontSize: Double, fallback: String? = nil, containerWidth: Double? = nil) -> Double? {
        let width = containerWidth ?? viewportWidth
        return resolver.scalar(style.values[property], axis: axis, fontSize: fontSize, containerWidth: width, containerHeight: viewportHeight)
            ?? fallback.flatMap { resolver.scalar(style.values[$0], axis: axis, fontSize: fontSize, containerWidth: width, containerHeight: viewportHeight) }
    }

    private func edgeInsets(style: SwiftUIResolvedStyle, prefix: String, fontSize: Double, containerWidth: Double? = nil) -> EdgeInsets {
        EdgeInsets(
            top: scalar(style, "\(prefix)Top", axis: .horizontal, fontSize: fontSize, containerWidth: containerWidth) ?? 0,
            leading: scalar(style, "\(prefix)Start", axis: .horizontal, fontSize: fontSize, containerWidth: containerWidth) ?? 0,
            bottom: scalar(style, "\(prefix)Bottom", axis: .horizontal, fontSize: fontSize, containerWidth: containerWidth) ?? 0,
            trailing: scalar(style, "\(prefix)End", axis: .horizontal, fontSize: fontSize, containerWidth: containerWidth) ?? 0
        )
    }

    private func borderInsets(_ visual: SwiftUIBoxVisual) -> EdgeInsets {
        EdgeInsets(
            top: visual.borders.top?.width ?? 0,
            leading: visual.borders.left?.width ?? 0,
            bottom: visual.borders.bottom?.width ?? 0,
            trailing: visual.borders.right?.width ?? 0
        )
    }

    private func applySizing(_ input: AnyView, style: SwiftUIResolvedStyle, visual: SwiftUIBoxVisual, padding: EdgeInsets, border: EdgeInsets, fontSize: Double, placement: PlacementContext, tag: String) -> AnyView {
        var view = input
        let borderBox = style.keyword("boxSizing", default: "content-box") == "border-box"
        // SwiftUI's padding consumes part of the following fixed-frame proposal. A
        // content-box width excludes those insets, while a border-box width already includes them.
        func outerWidth(_ value: Double) -> Double {
            borderBox ? value : value + padding.leading + padding.trailing + border.leading + border.trailing
        }
        func outerHeight(_ value: Double) -> Double {
            borderBox ? value : value + padding.top + padding.bottom + border.top + border.bottom
        }
        let widthValue = style.values["width"]
        var width = scalar(style, "width", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        if case .length(let length)? = widthValue, length.unit == "percent", let base = placement.containerWidth {
            width = outerWidth(length.value * base / 100)
        }
        var widthPercentIsFill = false
        if case .length(let length)? = widthValue, length.unit == "percent", length.value == 100 {
            // A 100% width is parent-relative in CSS. SwiftUI has no parent-relative length
            // modifier, so use the native fill proposal instead of resolving against the
            // viewport and overflowing padded ancestors. Other percentages keep the documented
            // viewport approximation.
            width = nil
            widthPercentIsFill = true
        }
        var height = scalar(style, "height", axis: .vertical, fontSize: fontSize).map(outerHeight)
        if case .length(let length)? = style.values["height"], length.unit == "percent", let base = placement.containerHeight {
            height = outerHeight(length.value * base / 100)
        }
        let minWidth = scalar(style, "minWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        let maxWidth = scalar(style, "maxWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        let minHeight = scalar(style, "minHeight", axis: .vertical, fontSize: fontSize).map(outerHeight)
        let maxHeight = scalar(style, "maxHeight", axis: .vertical, fontSize: fontSize).map(outerHeight)
        let display = effectiveDisplay(style, tag: tag)
        let fillWidth = placement.fillWidthProposal || widthPercentIsFill || style.keyword("width", default: "") == "fill" || (!style.has("width") && ["block", "flex", "grid"].contains(display))
        let fillHeight = placement.fillHeightProposal || style.keyword("height", default: "") == "fill"
        // Establish flexible block/fill sizing first. Exact and minimum/maximum frames then
        // clamp it; putting the infinite fill frame last would erase a finite max-width.
        if fillWidth || fillHeight || placement.stretchHorizontal || placement.stretchVertical {
            view = AnyView(view.frame(
                maxWidth: fillWidth || placement.stretchHorizontal ? .infinity : nil,
                maxHeight: fillHeight || placement.stretchVertical ? .infinity : nil,
                alignment: .topLeading
            ))
        }
        if width != nil || height != nil {
            view = AnyView(view.frame(width: width.map { CGFloat($0) }, height: height.map { CGFloat($0) }, alignment: .topLeading))
        }
        if minWidth != nil || maxWidth != nil || minHeight != nil || maxHeight != nil {
            view = AnyView(view.frame(
                minWidth: minWidth.map { CGFloat($0) },
                maxWidth: maxWidth.map { CGFloat($0) },
                minHeight: minHeight.map { CGFloat($0) },
                maxHeight: maxHeight.map { CGFloat($0) },
                alignment: .topLeading
            ))
        }
        if style.keyword("width", default: "") == "fit" || style.keyword("height", default: "") == "fit" {
            view = AnyView(view.fixedSize(
                horizontal: style.keyword("width", default: "") == "fit",
                vertical: style.keyword("height", default: "") == "fit"
            ))
        }
        return AnyView(view)
    }

    private func boxVisual(_ style: SwiftUIResolvedStyle, fontSize: Double) -> SwiftUIBoxVisual {
        var visual = SwiftUIBoxVisual(fill: style.color("background"))
        func corner(_ name: String) -> Double {
            scalar(style, name, axis: .horizontal, fontSize: fontSize, fallback: "borderRadius") ?? 0
        }
        visual.radii.topLeft = corner("borderTopLeftRadius")
        visual.radii.topRight = corner("borderTopRightRadius")
        visual.radii.bottomRight = corner("borderBottomRightRadius")
        visual.radii.bottomLeft = corner("borderBottomLeftRadius")
        func edgeWidth(_ edge: String) -> Double { scalar(style, "border\(edge)Width", axis: .horizontal, fontSize: fontSize, fallback: "borderWidth") ?? 0 }
        func edgeColor(_ edge: String) -> RGBAColor {
            if case .color(let hex) = style.values["border\(edge)Color"] ?? style.values["borderColor"] {
                return RGBAColor(hex: hex) ?? RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
            }
            return RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
        }
        func edgeStyle(_ edge: String) -> String {
            if case .keyword(let value) = style.values["border\(edge)Style"] ?? style.values["borderStyle"] { return value }
            return "solid"
        }
        func edge(_ name: String) -> BorderEdge? {
            let width = edgeWidth(name)
            guard width > 0, !["none", "hidden"].contains(edgeStyle(name)) else { return nil }
            return BorderEdge(width: width, color: edgeColor(name), style: edgeStyle(name))
        }
        visual.borders = BorderEdges(top: edge("Top"), right: edge("Right"), bottom: edge("Bottom"), left: edge("Left"))
        if case .fillLayers(let layers)? = style.values["fillLayers"], !layers.isEmpty {
            visual.fillLayers = layers
        }
        visual.dotColor = style.color("dotColor")
        visual.dotRadius = scalar(style, "dotRadius", axis: .horizontal, fontSize: fontSize) ?? 1
        visual.tileWidth = scalar(style, "tileWidth", axis: .horizontal, fontSize: fontSize) ?? 8
        visual.tileHeight = scalar(style, "tileHeight", axis: .vertical, fontSize: fontSize) ?? 8
        return visual
    }

    private func scrollAxes(_ style: SwiftUIResolvedStyle) -> Axis.Set {
        var axes: Axis.Set = []
        if ["scroll", "auto"].contains(style.keyword("overflowX", default: "visible")) { axes.insert(.horizontal) }
        if ["scroll", "auto"].contains(style.keyword("overflowY", default: "visible")) || presentationRoleImpliesScroll(style) { axes.insert(.vertical) }
        return axes
    }

    private func presentationRoleImpliesScroll(_ style: SwiftUIResolvedStyle) -> Bool { false }

    private func clipsOverflow(_ style: SwiftUIResolvedStyle) -> Bool {
        ["hidden", "clip"].contains(style.keyword("overflowX", default: "visible"))
            || ["hidden", "clip"].contains(style.keyword("overflowY", default: "visible"))
    }

    private func annotateUnrenderable(style input: SwiftUIResolvedStyle, tag: String) -> SwiftUIResolvedStyle {
        var style = input
        func add(_ property: String, _ text: String, _ reason: String) {
            guard !style.issues.contains(where: { $0.property == property && $0.text == text && $0.unrenderable }) else { return }
            style.issues.append(RenderIssue(property: property, text: text, reason: reason, unrenderable: true))
        }
        style = swiftUIAnnotateDecorationDetailsUnsupported(style: style)
        style = swiftUIAnnotateSecondaryAlignmentUnsupported(
            style: style,
            direction: layoutDirection(style, tag: tag),
            sharedLayout: false
        )
        let display = style.keyword("display", default: "block")
        if ["inline", "inline-block", "contents", "table", "table-cell", "table-row", "list-item", "inline-grid"].contains(display) {
            add("display", display, "SwiftUI has no exact CSS \(display) layout; drawn with the nearest stack")
        }
        if let direction = style.optionalKeyword("direction"), ["row-reverse", "column-reverse"].contains(direction) {
            add("direction", direction, "SwiftUI native stack has no reversed flex axis; use shared layout for exact order")
        }
        if style.has("gridTemplateColumns") || style.has("gridTemplateRows") || style.has("gridColumnStart") || style.has("gridColumnSpan") || style.has("gridRowStart") || style.has("gridRowSpan") || style.has("gridColumnMinimum") {
            add("grid", "grid placement", "SwiftUI Grid has no API for explicit CSS tracks and line placement")
        }
        let position = style.keyword("position", default: "static")
        if position == "sticky" {
            add("position", position, "SwiftUI has no document-scroll sticky positioning in a static capture")
        }
        if position == "fixed" {
            add("position", position, "fixed positioning is viewport-relative rather than parent-relative in this renderer")
        }
        for margin in ["marginTop", "marginBottom", "marginStart", "marginEnd"] where style.optionalKeyword(margin) == "auto" {
            add(margin, "auto", "SwiftUI has no direct auto-margin API outside the custom flex path")
        }
        if style.has("transform") { add("transform", "transform", "ordered transform matrices with CSS origins have no single native SwiftUI equivalent") }
        if style.has("backdropBlur") { add("backdropBlur", "backdropBlur", "SwiftUI materials do not expose an exact per-element blur radius") }
        if style.has("isolation") { add("isolation", style.keyword("isolation", default: ""), "SwiftUI has no explicit CSS stacking-context isolation API") }
        if style.has("borderCollapse") { add("borderCollapse", style.keyword("borderCollapse", default: ""), "SwiftUI has no CSS table border-collapse model") }
        if style.has("verticalAlign") { add("verticalAlign", style.keyword("verticalAlign", default: ""), "SwiftUI has no inline-level vertical-align outside text baselines") }
        if style.has("boxShadow") { add("boxShadow", style.keyword("boxShadow", default: "boxShadow"), "CSS shadow lists, spread and inset shadows are not representable by one SwiftUI shadow") }
        if case .fillLayers(let layers)? = style.values["fillLayers"] {
            for reason in DuiFillLayerPainter.unsupportedReasons(layers) {
                add("fillLayers", "fillLayers", reason)
            }
        }
        if tag == "img" || tag == "image" { add("content", tag, "image resource loading is outside the expanded-model renderer") }
        return style
    }

    // MARK: Text and placeholders

    private func textView(_ text: TextNode, parent: SwiftUIResolvedStyle, parentFontSize: Double) -> AnyView {
        var parts: [String] = []
        var issues: [RenderIssue] = []
        for part in text.parts {
            switch part {
            case .literal(.string(let value)): parts.append(value)
            case .literal(.number(let value)): parts.append(value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value))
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
        var style = inheritedOnly(parent)
        style.issues = issues
        let font = swiftUIFontSpec(style: style, resolver: resolver, containerWidth: viewportWidth, containerHeight: viewportHeight, parentFontSize: parentFontSize)
        let foreground = style.color("color").map(swiftUIColor) ?? Color.primary
        let spacing = scalar(style, "letterSpacing", axis: .font, fontSize: font.size) ?? 0
        let lineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize: font.size, containerWidth: viewportWidth, containerHeight: viewportHeight)
        let explicitLineSpacing = scalar(style, "lineSpacing", axis: .font, fontSize: font.size)
        let lineSpacing = explicitLineSpacing ?? max(0, (lineHeight ?? font.naturalLineHeight) - font.naturalLineHeight)
        let alignment: TextAlignment = switch style.keyword("textAlign", default: "start") {
        case "center": .center
        case "right", "end": .trailing
        default: .leading
        }
        var joined = parts.joined()
        switch style.keyword("textTransform", default: "none") {
        case "uppercase": joined = joined.uppercased()
        case "lowercase": joined = joined.lowercased()
        case "capitalize": joined = joined.capitalized
        default: break
        }
        var view = AnyView(Text(joined)
            .font(font.font)
            .italic(font.italic)
            .kerning(spacing)
            .lineSpacing(lineSpacing)
            .multilineTextAlignment(alignment)
            .foregroundStyle(foreground))
        let decoration = style.keyword("textDecorationLine", default: "none")
        if decoration == "underline" { view = AnyView(view.underline(true, color: foreground)) }
        if decoration == "line-through" { view = AnyView(view.strikethrough(true, color: foreground)) }
        let nowrap = style.keyword("whiteSpace", default: "normal") == "nowrap"
        return AnyView(
            view
                .lineLimit(nowrap ? 1 : nil)
                .fixedSize(horizontal: nowrap, vertical: true)
                .duiUnresolvedOverlay(style: style, enabled: unresolvedLabels)
        )
    }
}

private extension Array {
    func partitioned(by predicate: (Element) -> Bool) -> (matches: [Element], remainder: [Element]) {
        var matches: [Element] = []
        var remainder: [Element] = []
        for element in self {
            if predicate(element) { matches.append(element) } else { remainder.append(element) }
        }
        return (matches, remainder)
    }
}

extension View {
    func duiFrameReporter(id: String) -> some View {
        background(
            GeometryReader { proxy in
                Color.clear.preference(key: DuiFramePreferenceKey.self, value: [id: proxy.frame(in: .named("dui-swiftui-root"))])
            }
        )
    }

    @ViewBuilder
    func duiUnresolvedOverlay(style: SwiftUIResolvedStyle, enabled: Bool) -> some View {
        guard enabled, !style.issues.isEmpty else { return AnyView(self) }
        return AnyView(self
            .overlay {
                Rectangle()
                    .stroke(swiftUIColor(RGBAColor(hex: "#d97706")!), style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
                    .allowsHitTesting(false)
            }
            .overlay(alignment: .topTrailing) {
                if enabled {
                    SwiftUIUnresolvedBadge(count: style.issues.count, details: style.issues.map(\.detail).joined(separator: "\n"))
                        .fixedSize()
                        .offset(x: 4, y: -2)
                }
            }
        )
    }


    func shadowForModel(style: SwiftUIResolvedStyle, resolver: SwiftUIStyleResolver, fontSize: Double, containerWidth: Double, containerHeight: Double) -> AnyView {
        guard case .color(let hex) = style.values["shadowColor"], let color = RGBAColor(hex: hex) else {
            return AnyView(self)
        }
        func length(_ property: String) -> Double {
            resolver.scalar(style.values[property], axis: .horizontal, fontSize: fontSize, containerWidth: containerWidth, containerHeight: containerHeight) ?? 0
        }
        guard length("shadowSpread") == 0 else { return AnyView(self) }
        return AnyView(shadow(
            color: swiftUIColor(color),
            radius: max(0, length("shadowBlur") / 2),
            x: length("shadowX"),
            y: length("shadowY")
        ))
    }
}

private struct DuiRoundedShape: Shape {
    let radii: CornerRadii
    func path(in rect: CGRect) -> Path { duiRoundedPath(rect: rect, radii: radii) }
}
