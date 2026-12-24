import DuiMacModel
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

private let chromiumClosedSelectFlexChromeWidth = 17.0
private let closedSelectMinimumBorderBoxHeight = 24.0

private struct PlacementContext {
    var suppressMargins = false
    var suppressPositionOffsets = false
    var stretchHorizontal = false
    var stretchVertical = false
    var inGrid = false
    var parentDirection: String? = nil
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
    let diagnosticsStore: DuiDiagnosticStore?

    public init(model: SourceModel, environment: RenderEnvironment, unresolvedLabels: Bool = true, frameStore: DuiFrameStore? = nil, diagnosticsStore: DuiDiagnosticStore? = nil) {
        self.model = model
        self.environment = environment
        self.viewportWidth = environment.viewportWidth
        self.viewportHeight = environment.viewportHeight
        self.unresolvedLabels = unresolvedLabels
        self.frameStore = frameStore
        self.diagnosticsStore = diagnosticsStore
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

    public init(model: SourceModel, viewportWidth: Double, viewportHeight: Double, unresolvedLabels: Bool = true, frameStore: DuiFrameStore? = nil, diagnosticsStore: DuiDiagnosticStore? = nil) {
        self.init(
            model: model,
            environment: RenderEnvironment(viewportWidth: viewportWidth, viewportHeight: viewportHeight),
            unresolvedLabels: unresolvedLabels,
            frameStore: frameStore,
            diagnosticsStore: diagnosticsStore
        )
    }

    public var body: some View {
        let rootComponent = model.components.first
        return ZStack(alignment: .topLeading) {
            canvasColor(rootComponent).map(swiftUIColor) ?? Color.white
            if let rootComponent {
                nodeView(rootComponent.root, parent: documentParent, placement: PlacementContext(), parentFontSize: documentFontSize)?
                    .view
                    .frame(maxWidth: .infinity, alignment: .topLeading)
            } else {
                SwiftUIPlaceholderBox(reason: "unrenderable: model has no root component", subject: "unrenderable", dark: environment.colorScheme == "dark")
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
            let style = styleForElement(element, parent: parent, parentDirection: placement.parentDirection)
            guard style.keyword("display", default: "") != "none" else { return nil }
            diagnosticsStore?.record(nodeId: element.id, details: style.issues.map(\.detail))
            let rendered = elementView(element, style: style, parent: parent, placement: placement, parentFontSize: parentFontSize)
            return attachLayoutInfo(rendered, id: element.id, style: style, intrinsic: false)
        case .layer(let layer):
            let style = styleForLayer(layer, parent: parent, parentDirection: placement.parentDirection)
            guard style.keyword("display", default: "") != "none" else { return nil }
            diagnosticsStore?.record(nodeId: layer.id, details: style.issues.map(\.detail))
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
            if parent.keyword("whiteSpace", default: "normal") == "normal",
               let literal = expandedLiteralText(text.parts),
               !literal.isEmpty,
               literal.trimmingCharacters(in: .whitespacesAndNewlines).isEmpty {
                return nil
            }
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
            let rendered = AnyView(SwiftUIPlaceholderBox(reason: placeholder.reason, subject: placeholder.subject ?? "placeholder", dark: environment.colorScheme == "dark").duiFrameReporter(id: placeholder.id))
            return attachLayoutInfo(rendered, id: placeholder.id, style: SwiftUIResolvedStyle(), intrinsic: true)
        case .unsupported(let unsupported):
            var style = SwiftUIResolvedStyle()
            style.issues.append(RenderIssue(property: unsupported.nodeKind, text: unsupported.id, reason: "unsupported node kind in expanded input", unrenderable: true))
            diagnosticsStore?.record(nodeId: unsupported.id, details: style.issues.map(\.detail))
            let rendered = AnyView(SwiftUIPlaceholderBox(reason: "unrenderable: \(unsupported.nodeKind)", subject: "unrenderable", dark: environment.colorScheme == "dark"))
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

    private func styleForLayer(_ layer: LayerNode, parent: SwiftUIResolvedStyle, parentDirection: String? = nil) -> SwiftUIResolvedStyle {
        annotateUnrenderable(style: resolver.resolvedStyle(declarations: layer.style, parent: parent), tag: "layer", parentDirection: parentDirection)
    }

    func styleForElement(_ element: ElementNode, parent: SwiftUIResolvedStyle, parentDirection: String? = nil) -> SwiftUIResolvedStyle {
        styleForElementLike(tag: element.tag, role: element.role, props: element.props, declarations: element.style, unresolvedStyle: element.unresolvedStyle, parent: parent, parentDirection: parentDirection)
    }

    private func styleForElementLike(tag: String, role: String?, props: [String: Expr], declarations: [StyleDeclaration], unresolvedStyle: [UnresolvedStyle], parent: SwiftUIResolvedStyle, parentDirection: String? = nil) -> SwiftUIResolvedStyle {
        let resolved = resolver.resolvedStyle(
            declarations: displayClassDeclarations(props: props) + declarations,
            unresolvedStyle: unresolvedStyle,
            parent: parent
        )
        return annotateUnrenderable(style: applyingUserAgentDefaults(style: resolved, tag: tag, role: role), tag: tag, parentDirection: parentDirection)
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
        let style = inputStyle
        let childParent = style.withoutIssues
        let fontSize = resolver.scalar(
            style.values["fontSize"],
            axis: .font,
            fontSize: parentFontSize,
            containerWidth: viewportWidth,
            containerHeight: viewportHeight
        ) ?? parentFontSize

        let isSelect = tag.lowercased() == "select"
        let flowChildren = isSelect ? children.filter { child in
            if case .element(let element) = child { return element.tag.lowercased() != "option" }
            return true
        } : children
        let direction = layoutDirection(style)
        let childPresentations: [(node: ModelNode, style: SwiftUIResolvedStyle)] = flowChildren.map { child in
            (child, presentationStyle(child, parent: childParent, parentDirection: direction))
        }
        let separated = childPresentations.partitioned { presentation in
            let position = presentation.style.keyword("position", default: "static")
            return position == "absolute" || position == "fixed"
        }
        let custom = usesCustomFlexLayout(style: style, childStyles: separated.remainder.map(\.style))
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        let hasExplicitGridRows = fixedGridRowTracks(style) != nil

        let normalChildren: [RenderedNode] = separated.remainder.compactMap { child in
            var childPlacement = PlacementContext()
            let selfJustify = child.style.keyword("justifySelf", default: "auto")
            let effectiveJustify = selfJustify == "auto" ? containerJustify : selfJustify
            let selfAlign = child.style.keyword("alignSelf", default: "auto")
            let effectiveAlign = selfAlign == "auto" ? containerAlign : selfAlign
            childPlacement.suppressMargins = custom
            childPlacement.parentDirection = direction
            if direction == "grid" {
                childPlacement.inGrid = true
                childPlacement.stretchHorizontal = effectiveJustify == "stretch" && !child.style.has("width")
                childPlacement.stretchVertical = hasExplicitGridRows && effectiveAlign == "stretch" && !child.style.has("height")
            } else {
                childPlacement.stretchHorizontal = !horizontalLayout(direction) && effectiveAlign == "stretch" && (!custom || !child.style.has("width"))
                childPlacement.stretchVertical = horizontalLayout(direction) && effectiveAlign == "stretch" && (!custom || !child.style.has("height"))
            }
            return nodeView(child.node, parent: childParent, placement: childPlacement, parentFontSize: fontSize)
        }
        let absoluteChildren: [RenderedNode] = separated.matches.compactMap { child in
            var childPlacement = PlacementContext()
            childPlacement.suppressPositionOffsets = true
            return nodeView(child.node, parent: childParent, placement: childPlacement, parentFontSize: fontSize)
        }

        var content: AnyView
        if tag.lowercased() == "svg" {
            let intrinsicSVGWidth = scalar(style, "width", axis: .horizontal, fontSize: fontSize)
            let intrinsicSVGHeight = scalar(style, "height", axis: .vertical, fontSize: fontSize)
            content = AnyView(SwiftUISVGContent(document: DuiSVGDocument(tag: tag, props: props, children: children, intrinsicWidth: intrinsicSVGWidth, intrinsicHeight: intrinsicSVGHeight), frameStore: frameStore))
        } else if isSelect {
            content = selectControlView(props: props, children: children, style: childParent, parentFontSize: fontSize)
        } else if direction == "block", separated.matches.isEmpty,
                  let inline = inlineConcatenation(children, parent: childParent, parentFontSize: fontSize) {
            content = inlineContentView(inline, style: childParent, parentFontSize: fontSize)
        } else {
            content = containerView(
                direction: direction,
                style: style,
                children: normalChildren,
                custom: custom,
                fontSize: fontSize
            )
        }
        if isSelect, let zeroFrames = selectZeroOptionFrames(children) {
            content = AnyView(content.overlay(alignment: .topLeading) { zeroFrames })
        }
        if scrollAxes(style) != [] {
            content = AnyView(ScrollView(scrollAxes(style)) { content })
        }

        let visual = boxVisual(style, fontSize: fontSize)
        let padding = edgeInsets(style: style, prefix: "padding", fontSize: fontSize)
        let border = borderInsets(visual)
        var view = AnyView(content
            .padding(padding)
            .padding(border))

        if clipsOverflow(style) {
            view = AnyView(view.clipShape(DuiRoundedShape(radii: visual.radii)))
        }

        view = applySizing(
            view,
            style: style,
            visual: visual,
            padding: padding,
            border: border,
            fontSize: fontSize,
            placement: tag.lowercased() == "svg" ? PlacementContext(suppressMargins: placement.suppressMargins, suppressPositionOffsets: placement.suppressPositionOffsets) : placement,
            intrinsicContentWidth: isSelect && !style.has("width") ? selectIntrinsicContentWidth(children: children, style: style, parentFontSize: fontSize) : nil,
            stackDirection: custom || isSelect || tag.lowercased() == "svg" ? nil : direction,
            formControlBorderBox: isSelect,
            defaultInlineLevel: isInlineLevelTag(tag)
        )

        view = AnyView(view.background(SwiftUIBoxPaint(visual: visual)))

        if !absoluteChildren.isEmpty {
            view = AnyView(view.overlay(alignment: .topLeading) {
                absoluteOverlay(absoluteChildren, fontSize: fontSize)
            })
        }

        view = AnyView(view.duiFrameReporter(id: id))
        if style.keyword("marginStart", default: "") == "auto", style.keyword("marginEnd", default: "") == "auto" {
            view = AnyView(view.frame(maxWidth: .infinity, alignment: .center))
        }
        if !placement.suppressMargins {
            view = AnyView(view.padding(edgeInsets(style: style, prefix: "margin", fontSize: fontSize)))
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

    private func presentationStyle(_ node: ModelNode, parent: SwiftUIResolvedStyle, parentDirection: String? = nil) -> SwiftUIResolvedStyle {
        switch node {
        case .element(let element): return styleForElement(element, parent: parent, parentDirection: parentDirection)
        case .layer(let layer): return styleForLayer(layer, parent: parent, parentDirection: parentDirection)
        default: return SwiftUIResolvedStyle()
        }
    }

    private func horizontalLayout(_ direction: String) -> Bool { direction == "row" }

    private func layoutDirection(_ style: SwiftUIResolvedStyle) -> String {
        if let direction = style.optionalKeyword("direction") {
            switch direction {
            case "row", "column", "overlay": return direction
            case "row-reverse": return "row"
            case "column-reverse": return "column"
            default: break
            }
        }
        let display = style.keyword("display", default: "block")
        if display == "flex" || display == "inline-flex" { return "row" }
        if display == "grid" || display == "inline-grid" { return "grid" }
        return "block"
    }

    private func usesCustomFlexLayout(style: SwiftUIResolvedStyle, childStyles: [SwiftUIResolvedStyle]) -> Bool {
        let direction = layoutDirection(style)
        guard direction == "row" || direction == "column" else { return false }
        if style.keyword("wrap", default: "nowrap") == "wrap" { return true }
        // Native stacks share one cross-axis alignment. Only an effective
        // child override needs independent placement on a single line.
        let alignment = style.keyword("alignItems", default: "stretch")
        if childStyles.contains(where: { child in
            let own = child.keyword("alignSelf", default: "auto")
            return own != "auto" && own != alignment && secondaryAlignSelfSupported.contains(own)
        }) { return true }
        return childStyles.contains { child in
            child.number("grow", default: 0) != 0
                || child.number("shrink", default: 1) != 1
                || child.has("flexBasis")
                || child.optionalKeyword("marginTop") == "auto"
                || child.optionalKeyword("marginBottom") == "auto"
                || child.optionalKeyword("marginStart") == "auto"
                || child.optionalKeyword("marginEnd") == "auto"
        }
    }

    // MARK: Native containers

    private func containerView(direction: String, style: SwiftUIResolvedStyle, children: [RenderedNode], custom: Bool, fontSize: Double) -> AnyView {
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
            if let tracks = fixedGridTracks(style) {
                let rowTracks = fixedGridRowTracks(style)
                var rows: [[RenderedNode]] = []
                for child in ordered {
                    if rows.isEmpty || rows[rows.count - 1].count == tracks.count { rows.append([]) }
                    rows[rows.count - 1].append(child)
                }
                return AnyView(VStack(alignment: .leading, spacing: rowGap) {
                    ForEach(Array(rows.enumerated()), id: \.offset) { rowIndex, row in
                        let rowHeight = rowTracks.flatMap { rowIndex < $0.count ? $0[rowIndex] : nil }
                        HStack(alignment: .top, spacing: columnGap) {
                            ForEach(Array(row.enumerated()), id: \.offset) { column, child in
                                gridCellView(child, containerStyle: style, width: tracks[column], height: rowHeight)
                            }
                        }
                    }
                })
            }
            // Implicit/auto-flow grids are one-column in the current expanded input. Inline-axis
            // cell placement is therefore representable with a full-width per-cell frame.
            return AnyView(VStack(alignment: .leading, spacing: rowGap) {
                ForEach(Array(gridAlignedViews(ordered, style: style).enumerated()), id: \.offset) { _, view in view }
            })
        default:
            return AnyView(VStack(alignment: .leading, spacing: rowGap) {
                ForEach(Array(ordered.enumerated()), id: \.offset) { _, child in child.view }
            })
        }
    }

    private func fixedGridTracks(_ style: SwiftUIResolvedStyle) -> [CGFloat]? {
        fixedPixelTracks(style.values["gridTemplateColumns"])
    }

    private func fixedGridRowTracks(_ style: SwiftUIResolvedStyle) -> [CGFloat]? {
        fixedPixelTracks(style.values["gridTemplateRows"])
    }

    private func fixedPixelTracks(_ value: StyleValue?) -> [CGFloat]? {
        guard case .tracks(let tracks)? = value, !tracks.isEmpty else { return nil }
        var sizes: [CGFloat] = []
        for track in tracks {
            guard case .length(let length) = track, length.unit == "px" else { return nil }
            sizes.append(CGFloat(length.value))
        }
        return sizes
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

    private func gridCellView(_ child: RenderedNode, containerStyle: SwiftUIResolvedStyle, width: CGFloat, height: CGFloat?) -> AnyView {
        let containerJustify = containerStyle.keyword("justifyItems", default: "stretch")
        let ownJustify = child.style.keyword("justifySelf", default: "auto")
        let effectiveJustify = ownJustify == "auto" ? containerJustify : ownJustify
        let containerAlign = containerStyle.keyword("alignItems", default: "stretch")
        let ownAlign = child.style.keyword("alignSelf", default: "auto")
        let effectiveAlign = ownAlign == "auto" ? containerAlign : ownAlign
        let alignment = Alignment(
            horizontal: horizontalCellAlignment(effectiveJustify),
            vertical: verticalCellAlignment(effectiveAlign)
        )
        return AnyView(child.view.frame(width: width, height: height, alignment: alignment))
    }

    private func gridAlignedViews(_ children: [RenderedNode], style: SwiftUIResolvedStyle) -> [AnyView] {
        let containerJustify = style.keyword("justifyItems", default: "stretch")
        let containerAlign = style.keyword("alignItems", default: "stretch")
        return children.map { child in
            let ownJustify = child.style.keyword("justifySelf", default: "auto")
            let effectiveJustify = ownJustify == "auto" ? containerJustify : ownJustify
            let ownAlign = child.style.keyword("alignSelf", default: "auto")
            let effectiveAlign = ownAlign == "auto" ? containerAlign : ownAlign
            let horizontal = horizontalCellAlignment(effectiveJustify)
            if children.count == 1, effectiveAlign == "center" || effectiveAlign == "end" {
                let vertical = verticalCellAlignment(effectiveAlign)
                return AnyView(child.view.frame(maxWidth: .infinity, maxHeight: .infinity, alignment: Alignment(horizontal: horizontal, vertical: vertical)))
            }
            return AnyView(child.view.frame(maxWidth: .infinity, alignment: Alignment(horizontal: horizontal, vertical: .top)))
        }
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
                .zIndex(style.number("zIndex", default: 0))
        )
    }

    // MARK: Dimensions, paint and effects

    private func scalar(_ style: SwiftUIResolvedStyle, _ property: String, axis: SwiftUILengthAxis, fontSize: Double, fallback: String? = nil) -> Double? {
        resolver.scalar(style.values[property], axis: axis, fontSize: fontSize, containerWidth: viewportWidth, containerHeight: viewportHeight)
            ?? fallback.flatMap { resolver.scalar(style.values[$0], axis: axis, fontSize: fontSize, containerWidth: viewportWidth, containerHeight: viewportHeight) }
    }

    private func edgeInsets(style: SwiftUIResolvedStyle, prefix: String, fontSize: Double) -> EdgeInsets {
        EdgeInsets(
            top: scalar(style, "\(prefix)Top", axis: .horizontal, fontSize: fontSize) ?? 0,
            leading: scalar(style, "\(prefix)Start", axis: .horizontal, fontSize: fontSize) ?? 0,
            bottom: scalar(style, "\(prefix)Bottom", axis: .horizontal, fontSize: fontSize) ?? 0,
            trailing: scalar(style, "\(prefix)End", axis: .horizontal, fontSize: fontSize) ?? 0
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

    private func applySizing(_ input: AnyView, style: SwiftUIResolvedStyle, visual: SwiftUIBoxVisual, padding: EdgeInsets, border: EdgeInsets, fontSize: Double, placement: PlacementContext, intrinsicContentWidth: Double? = nil, stackDirection: String?, formControlBorderBox: Bool = false, defaultInlineLevel: Bool = false) -> AnyView {
        var view = input
        let borderBox = style.has("boxSizing") ? style.keyword("boxSizing", default: "content-box") == "border-box" : formControlBorderBox
        func outerWidth(_ value: Double) -> Double {
            borderBox ? value : value + padding.leading + padding.trailing + border.leading + border.trailing
        }
        func outerHeight(_ value: Double) -> Double {
            borderBox ? value : value + padding.top + padding.bottom + border.top + border.bottom
        }
        let widthValue = style.values["width"]
        var width = scalar(style, "width", axis: .horizontal, fontSize: fontSize).map(outerWidth)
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
        if formControlBorderBox, !style.has("height"), let resolvedHeight = height {
            height = max(resolvedHeight, closedSelectMinimumBorderBoxHeight)
        }
        let minWidth = scalar(style, "minWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        let maxWidth = scalar(style, "maxWidth", axis: .horizontal, fontSize: fontSize).map(outerWidth)
        let minHeight = scalar(style, "minHeight", axis: .vertical, fontSize: fontSize).map(outerHeight)
        let maxHeight = scalar(style, "maxHeight", axis: .vertical, fontSize: fontSize).map(outerHeight)
        let display = style.keyword("display", default: "block")
        if width == nil, let intrinsicContentWidth {
            width = outerWidth(intrinsicContentWidth)
        }
        let displayFills = ["flex", "grid"].contains(display) || (display == "block" && (style.has("display") || !defaultInlineLevel))
        let autoFillWidth = intrinsicContentWidth == nil && !style.has("width") && displayFills && (!placement.inGrid || placement.stretchHorizontal)
        let fillWidth = widthPercentIsFill || style.keyword("width", default: "") == "fill" || autoFillWidth
        let fillHeight = style.keyword("height", default: "") == "fill"
        // Stack alignment positions siblings within their intrinsic bounds.
        // Position the stack itself in the remaining cross-axis space too.
        var frameAlignment = Alignment.topLeading
        switch (stackDirection, style.keyword("alignItems", default: "stretch")) {
        case ("row", "center"): frameAlignment = .leading
        case ("row", "end"): frameAlignment = .bottomLeading
        case ("column", "center"): frameAlignment = .top
        case ("column", "end"): frameAlignment = .topTrailing
        default: break
        }
        // Establish flexible block/fill sizing first. Exact and minimum/maximum frames then
        // clamp it; putting the infinite fill frame last would erase a finite max-width.
        if fillWidth || fillHeight || placement.stretchHorizontal || placement.stretchVertical {
            view = AnyView(view.frame(
                maxWidth: fillWidth || placement.stretchHorizontal ? .infinity : nil,
                maxHeight: fillHeight || placement.stretchVertical ? .infinity : nil,
                alignment: frameAlignment
            ))
        }
        if width != nil || height != nil {
            view = AnyView(view.frame(width: width.map { CGFloat($0) }, height: height.map { CGFloat($0) }, alignment: frameAlignment))
        }
        if minWidth != nil || maxWidth != nil || minHeight != nil || maxHeight != nil {
            view = AnyView(view.frame(
                minWidth: minWidth.map { CGFloat($0) },
                maxWidth: maxWidth.map { CGFloat($0) },
                minHeight: minHeight.map { CGFloat($0) },
                maxHeight: maxHeight.map { CGFloat($0) },
                alignment: frameAlignment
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

    func boxVisual(_ style: SwiftUIResolvedStyle, fontSize: Double) -> SwiftUIBoxVisual {
        var visual = SwiftUIBoxVisual(fill: style.color("background"))
        visual.fillLayers = style.values["fillLayers"]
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

    private func annotateUnrenderable(style input: SwiftUIResolvedStyle, tag: String, parentDirection: String? = nil) -> SwiftUIResolvedStyle {
        var style = input
        func add(_ property: String, _ text: String, _ reason: String) {
            guard !style.issues.contains(where: { $0.property == property && $0.text == text && $0.unrenderable }) else { return }
            style.issues.append(RenderIssue(property: property, text: text, reason: reason, unrenderable: true))
        }
        style = swiftUIAnnotateDecorationDetailsUnsupported(style: style)
        style = swiftUIAnnotateSecondaryAlignmentUnsupported(
            style: style,
            direction: layoutDirection(style),
            parentDirection: parentDirection,
            sharedLayout: false
        )
        let display = style.keyword("display", default: "block")
        if ["inline", "inline-block", "contents", "table", "table-cell", "table-row", "list-item", "inline-grid"].contains(display) {
            add("display", display, "SwiftUI has no exact CSS \(display) layout; drawn with the nearest stack")
        }
        if let direction = style.optionalKeyword("direction"), ["row-reverse", "column-reverse"].contains(direction) {
            add("direction", direction, "SwiftUI native stack has no reversed flex axis; use shared layout for exact order")
        }
        if style.has("gridColumnStart") || style.has("gridColumnSpan") || style.has("gridRowStart") || style.has("gridRowSpan") || style.has("gridColumnMinimum") || (style.has("gridTemplateColumns") && fixedGridTracks(style) == nil) || (style.has("gridTemplateRows") && fixedGridRowTracks(style) == nil) {
            add("grid", "grid placement", "SwiftUI supports only fixed pixel grid tracks in the native grid path")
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
        if tag == "img" || tag == "image" { add("content", tag, "image resource loading is outside the expanded-model renderer") }
        return style
    }

    private func isInlineLevelTag(_ tag: String) -> Bool {
        let lowered = tag.lowercased()
        let inlineTags: Set<String> = [
            "a", "abbr", "b", "bdi", "bdo", "br", "button", "cite", "code", "data", "dfn",
            "em", "i", "img", "input", "kbd", "label", "mark", "meter", "output", "picture",
            "progress", "q", "ruby", "s", "samp", "select", "small", "span", "strong", "sub",
            "sup", "svg", "textarea", "time", "u", "var", "wbr",
        ]
        if inlineTags.contains(lowered) || lowered.contains("-") { return true }
        if let first = tag.first, first.isUppercase { return true }
        let blockTags: Set<String> = [
            "address", "article", "aside", "blockquote", "details", "dialog", "div", "dl", "fieldset",
            "figcaption", "figure", "footer", "form", "h1", "h2", "h3", "h4", "h5", "h6", "header",
            "hr", "li", "main", "nav", "ol", "p", "pre", "section", "table", "ul", "layer",
        ]
        return !blockTags.contains(lowered)
    }


    private func expandedLiteralText(_ parts: [Expr]) -> String? {
        var output = ""
        for part in parts {
            switch part {
            case .literal(.string(let value)): output += value
            case .literal(.number(let value)): output += value.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(value)) : String(value)
            case .literal(.bool(let value)): output += value ? "true" : "false"
            case .undefined, .literal(.null): break
            default: return nil
            }
        }
        return output
    }

    private func literalTextTree(_ node: ModelNode) -> String? {
        switch node {
        case .text(let text): return expandedLiteralText(text.parts)
        case .element(let element):
            var output = ""
            for child in element.children {
                guard let text = literalTextTree(child) else { return nil }
                output += text
            }
            return output
        case .fragment(let fragment):
            var output = ""
            for child in fragment.children {
                guard let text = literalTextTree(child) else { return nil }
                output += text
            }
            return output
        default: return nil
        }
    }

    private func literalProp(_ props: [String: Expr], _ name: String) -> String? {
        guard case .literal(.string(let value))? = props[name] else { return nil }
        return value
    }

    private func selectOptions(_ children: [ModelNode]) -> [ElementNode] {
        children.compactMap { child in
            guard case .element(let element) = child, element.tag.lowercased() == "option" else { return nil }
            return element
        }
    }

    func selectedSelectText(props: [String: Expr], children: [ModelNode]) -> String {
        let options = selectOptions(children)
        let selectedValue = literalProp(props, "value")
        let selected = selectedValue.flatMap { value in
            options.first { literalProp($0.props, "value") == value }
        } ?? options.first
        return selected.flatMap { literalTextTree(.element($0)) } ?? ""
    }

    private func measurementFontSpec(style: SwiftUIResolvedStyle, parentFontSize: Double) -> FontSpec {
        let fontSize = resolver.scalar(style.values["fontSize"], axis: .font, fontSize: parentFontSize, containerWidth: viewportWidth, containerHeight: viewportHeight) ?? parentFontSize
        var families: [String] = []
        if case .keyword(let list) = style.values["fontFamily"] {
            families = list.split(separator: ",").map { String($0).trimmingCharacters(in: .whitespacesAndNewlines) }
        }
        return FontSpec(
            families: families,
            size: fontSize,
            weight: style.number("fontWeight", default: 400),
            italic: style.keyword("fontStyle", default: "normal") == "italic"
        )
    }

    func selectIntrinsicContentWidth(children: [ModelNode], style: SwiftUIResolvedStyle, parentFontSize: Double) -> Double {
        let spec = measurementFontSpec(style: style, parentFontSize: parentFontSize)
        let letterSpacing = scalar(style, "letterSpacing", axis: .font, fontSize: spec.size) ?? 0
        let textWidth = selectOptions(children).reduce(0.0) { width, option in
            guard let text = literalTextTree(.element(option)) else { return width }
            return max(width, Double(TextEngine.measure(text, font: spec, letterSpacing: letterSpacing).width))
        }
        let horizontalPadding = (scalar(style, "paddingStart", axis: .horizontal, fontSize: spec.size) ?? 0)
            + (scalar(style, "paddingEnd", axis: .horizontal, fontSize: spec.size) ?? 0)
        func borderWidth(_ edge: String) -> Double {
            scalar(style, "border\(edge)Width", axis: .horizontal, fontSize: spec.size, fallback: "borderWidth") ?? 0
        }
        return textWidth + chromiumClosedSelectFlexChromeWidth + horizontalPadding + borderWidth("Left") + borderWidth("Right")
    }

    private func styledInlineText(_ input: String, style: SwiftUIResolvedStyle, parentFontSize: Double) -> Text {
        let font = swiftUIFontSpec(style: style, resolver: resolver, containerWidth: viewportWidth, containerHeight: viewportHeight, parentFontSize: parentFontSize)
        var text = input
        switch style.keyword("textTransform", default: "none") {
        case "uppercase": text = text.uppercased()
        case "lowercase": text = text.lowercased()
        case "capitalize": text = text.capitalized
        default: break
        }
        var run = Text(text).font(font.font)
        if font.italic { run = run.italic() }
        let foreground = style.color("color").map(swiftUIColor) ?? Color.primary
        run = run.foregroundColor(foreground)
        if let spacing = scalar(style, "letterSpacing", axis: .font, fontSize: font.size), spacing != 0 {
            run = run.kerning(spacing)
        }
        switch style.keyword("textDecorationLine", default: "none") {
        case "underline": run = run.underline(true, color: foreground)
        case "line-through": run = run.strikethrough(true, color: foreground)
        default: break
        }
        return run
    }

    private func selectControlView(props: [String: Expr], children: [ModelNode], style: SwiftUIResolvedStyle, parentFontSize: Double) -> AnyView {
        let text = styledInlineText(selectedSelectText(props: props, children: children), style: style, parentFontSize: parentFontSize)
        guard style.has("height") else { return AnyView(text) }
        return AnyView(text.frame(maxHeight: .infinity, alignment: .leading))
    }

    private func selectZeroOptionFrames(_ children: [ModelNode]) -> AnyView? {
        let options = selectOptions(children)
        guard !options.isEmpty else { return nil }
        return AnyView(ZStack(alignment: .topLeading) {
            ForEach(Array(options.enumerated()), id: \.offset) { _, option in
                Color.clear
                    .frame(width: 0, height: 0)
                    .duiFrameReporter(id: option.id)
            }
        })
    }

    private func inlineLayoutCompatible(_ style: SwiftUIResolvedStyle) -> Bool {
        let display = style.optionalKeyword("display")
        if let display, !["inline", "inline-block"].contains(display) { return false }
        if style.keyword("position", default: "static") != "static" { return false }
        for key in ["direction", "width", "height", "minWidth", "maxWidth", "minHeight", "maxHeight", "grow", "shrink", "flexBasis", "background", "opacity"] where style.has(key) {
            return false
        }
        for key in ["paddingTop", "paddingBottom", "paddingStart", "paddingEnd", "marginTop", "marginBottom", "marginStart", "marginEnd", "borderTopWidth", "borderRightWidth", "borderBottomWidth", "borderLeftWidth", "borderWidth"] {
            if let value = style.values[key], case .length(let length) = value, length.value != 0 { return false }
        }
        return true
    }

    private func inlineRun(_ node: ModelNode, parent: SwiftUIResolvedStyle, parentFontSize: Double) -> (text: Text, element: Bool)? {
        switch node {
        case .text(let text):
            guard let value = expandedLiteralText(text.parts) else { return nil }
            return (styledInlineText(value, style: inheritedOnly(parent), parentFontSize: parentFontSize), false)
        case .element(let element):
            let inlineTags: Set<String> = ["a", "abbr", "b", "cite", "code", "em", "i", "label", "small", "span", "strong", "sub", "sup", "time", "u"]
            let style = styleForElement(element, parent: parent)
            guard inlineTags.contains(element.tag.lowercased()) || ["inline", "inline-block"].contains(style.optionalKeyword("display") ?? "") else { return nil }
            guard inlineLayoutCompatible(style) else { return nil }
            let fontSize = resolver.scalar(style.values["fontSize"], axis: .font, fontSize: parentFontSize, containerWidth: viewportWidth, containerHeight: viewportHeight) ?? parentFontSize
            var combined: Text?
            for child in element.children {
                guard let childRun = inlineRun(child, parent: style.withoutIssues, parentFontSize: fontSize) else { return nil }
                combined = combined.map { $0 + childRun.text } ?? childRun.text
            }
            guard var run = combined else { return nil }
            if element.children.isEmpty { run = Text("") }
            return (run, true)
        case .fragment(let fragment):
            var combined: Text?
            for child in fragment.children {
                guard let childRun = inlineRun(child, parent: parent, parentFontSize: parentFontSize) else { return nil }
                combined = combined.map { $0 + childRun.text } ?? childRun.text
            }
            guard let run = combined else { return nil }
            return (run, false)
        default:
            return nil
        }
    }

    func inlineConcatenation(_ nodes: [ModelNode], parent: SwiftUIResolvedStyle, parentFontSize: Double) -> Text? {
        guard nodes.count > 1 else { return nil }
        var combined: Text?
        var inlineElements = 0
        for node in nodes {
            guard let run = inlineRun(node, parent: parent, parentFontSize: parentFontSize) else { return nil }
            if run.element { inlineElements += 1 }
            combined = combined.map { $0 + run.text } ?? run.text
        }
        guard inlineElements > 0, let combined else { return nil }
        return combined
    }

    private func inlineContentView(_ text: Text, style: SwiftUIResolvedStyle, parentFontSize: Double) -> AnyView {
        let font = swiftUIFontSpec(style: style, resolver: resolver, containerWidth: viewportWidth, containerHeight: viewportHeight, parentFontSize: parentFontSize)
        let lineHeight = resolver.lineHeight(style.values["lineHeight"], fontSize: font.size, containerWidth: viewportWidth, containerHeight: viewportHeight)
        let explicitLineSpacing = scalar(style, "lineSpacing", axis: .font, fontSize: font.size)
        let lineSpacing = explicitLineSpacing ?? max(0, (lineHeight ?? font.naturalLineHeight) - font.naturalLineHeight)
        let alignment: TextAlignment = switch style.keyword("textAlign", default: "start") {
        case "center": .center
        case "right", "end": .trailing
        default: .leading
        }
        let frameAlignment: Alignment = switch style.keyword("textAlign", default: "start") {
        case "center": .center
        case "right", "end": .trailing
        default: .leading
        }
        return AnyView(text
            .lineSpacing(lineSpacing)
            .multilineTextAlignment(alignment)
            .frame(maxWidth: .infinity, minHeight: lineHeight.map { CGFloat($0) }, alignment: frameAlignment))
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
        var measured = AnyView(view
            .lineLimit(nowrap ? 1 : nil)
            .fixedSize(horizontal: nowrap, vertical: true))
        if let lineHeight {
            measured = AnyView(measured.frame(minHeight: CGFloat(lineHeight), alignment: .center))
        }
        return AnyView(measured.duiUnresolvedOverlay(style: style, enabled: unresolvedLabels))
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
        guard !style.issues.isEmpty else { return AnyView(self) }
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
                        .alignmentGuide(.trailing) { _ in -4 }
                        .alignmentGuide(.top) { _ in 2 }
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
