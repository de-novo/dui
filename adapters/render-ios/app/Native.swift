import SwiftUI
import UIKit

// Native SwiftUI rendering path. Layout is expressed with SwiftUI layout primitives;
// the adapter resolves schema units to numbers and feeds those numbers into native
// .frame, .padding, HStack/VStack/Grid spacing, alignment, offset and position calls.
struct NativeRenderView: View {
    let model: SourceModel
    let environment: RenderEnvironment

    var tokens: [String: StyleValue] {
        Dictionary(uniqueKeysWithValues: (model.tokens ?? []).map { ($0.id, $0.value) })
    }

    var rootBackground: Color? {
        guard case .element(let element)? = model.components.first?.root else { return nil }
        let style = computeStyle(declarations: element.style, parent: nil, tokens: tokens, environment: environment)
        guard let rgba = style.color("background", default: nil) else { return nil }
        return Color(cgColor: rgba.cgColor)
    }

    var body: some View {
        // The root element's background propagates to the whole viewport canvas,
        // matching CSS root-background propagation; children then paint on top.
        if let root = model.components.first?.root {
            NativeNodeView(node: root, parent: nil, tokens: tokens, environment: environment)
                .frame(width: environment.size.width, height: environment.size.height, alignment: .topLeading)
                .background(rootBackground ?? Color.white)
        } else {
            Color.white.frame(width: environment.size.width, height: environment.size.height, alignment: .topLeading)
        }
    }
}

struct NativeNodeView: View {
    let node: Node
    let parent: ComputedStyle?
    let tokens: [String: StyleValue]
    let environment: RenderEnvironment

    var body: some View {
        AnyView(render(node, parent: parent))
    }

    func length(_ value: StyleValue?, percentBase: Double, fontSize: Double = 16) -> Double? {
        guard let value else { return nil }
        return resolveLengthValue(value, context: LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: percentBase))
    }

    func length(_ property: String, style: ComputedStyle, percentBase: Double) -> Double? {
        guard let value = style.value(property) else { return nil }
        return length(value, percentBase: percentBase, fontSize: style.fontSize)
    }

    func swiftUIColor(_ rgba: RGBA?) -> Color? {
        guard let rgba else { return nil }
        return Color(cgColor: rgba.cgColor)
    }

    func cg(_ value: Double?) -> CGFloat? { value.map { CGFloat($0) } }
    func cg(_ value: Double) -> CGFloat { CGFloat(value) }

    func exprText(_ expr: Expr) -> String {
        if expr.kind == "literal", let value = expr.value {
            switch value {
            case .string(let text): return text
            case .number(let number): return number.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(number)) : String(number)
            case .bool(let value): return String(value)
            case .null: return ""
            default: return ""
            }
        }
        return ""
    }

    func render(_ node: Node, parent: ComputedStyle?) -> any View {
        switch node {
        case .text(let text):
            let style = parent ?? ComputedStyle()
            var view = AnyView(Text(text.parts.map(exprText).joined()))
            if let color = swiftUIColor(style.color("color", default: nil)) { view = AnyView(view.foregroundStyle(color)) }
            view = AnyView(view.font(.system(size: style.fontSize)))
            return applyTextStyle(view, style: style)
        case .element(let element):
            let style = computeStyle(declarations: element.style, parent: parent, tokens: tokens, environment: environment)
            return renderElement(element, style: style)
        case .layer(_, let declarations, let child):
            let style = computeStyle(declarations: declarations, parent: parent, tokens: tokens, environment: environment)
            let childView = NativeNodeView(node: child, parent: style, tokens: tokens, environment: environment)
            return applyFrameAndLayoutModifiers(AnyView(childView), style: style)
        case .fragment(let fragment):
            return ForEach(Array(fragment.children.enumerated()), id: \.offset) { _, child in
                NativeNodeView(node: child, parent: parent, tokens: tokens, environment: environment)
            }
        case .placeholder(let placeholder):
            return AnyView(
                Text(placeholder.reason)
                    .font(.system(size: 10))
                    .foregroundStyle(Color(red: 0.6, green: 0.3, blue: 0))
                    .padding(6)
                    .frame(maxWidth: .infinity, minHeight: 44, alignment: .topLeading)
                    .background(Color(red: 1, green: 0.97, blue: 0.92))
                    .overlay(Rectangle().stroke(Color(red: 0.85, green: 0.45, blue: 0.02), lineWidth: 1))
            )
        case .unsupported(let kind, _):
            return Text("unsupported: \(kind)").font(.system(size: 10)).foregroundStyle(.orange).border(.orange)
        }
    }

    func horizontalAlignment(_ style: ComputedStyle) -> HorizontalAlignment {
        switch style.keyword("alignItems", default: "stretch") {
        case "center": return .center
        case "end": return .trailing
        default: return .leading
        }
    }

    func verticalAlignment(_ style: ComputedStyle) -> VerticalAlignment {
        switch style.keyword("alignItems", default: "stretch") {
        case "center": return .center
        case "end": return .bottom
        case "baseline": return .firstTextBaseline
        default: return .top
        }
    }

    func stackSpacing(_ style: ComputedStyle, axis: String) -> Double? {
        let property = axis == "row" ? "columnGap" : "rowGap"
        if let explicit = length(property, style: style, percentBase: environment.size.width) { return explicit }
        return length("gap", style: style, percentBase: environment.size.width)
    }

    func renderChildren(_ children: [Node], style: ComputedStyle) -> AnyView {
        let rendered = children.map { child -> AnyView in AnyView(NativeNodeView(node: child, parent: style, tokens: tokens, environment: environment)) }
        let direction = style.keyword("direction", default: "column")
        let display = style.display
        if display == "grid" || display == "inline-grid" {
            return AnyView(Grid(horizontalSpacing: stackSpacing(style, axis: "row") ?? 0, verticalSpacing: stackSpacing(style, axis: "column") ?? 0) {
                GridRow {
                    ForEach(Array(rendered.enumerated()), id: \.offset) { _, child in child }
                }
            })
        }
        if display == "flex" || display == "inline-flex" || direction == "row" {
            return AnyView(HStack(alignment: verticalAlignment(style), spacing: cg(stackSpacing(style, axis: "row"))) {
                ForEach(Array(rendered.enumerated()), id: \.offset) { _, child in child }
            })
        }
        return AnyView(VStack(alignment: horizontalAlignment(style), spacing: cg(stackSpacing(style, axis: "column"))) {
            ForEach(Array(rendered.enumerated()), id: \.offset) { _, child in child }
        })
    }

    func renderElement(_ element: Element, style: ComputedStyle) -> AnyView {
        var content: AnyView
        if let children = element.children, !children.isEmpty {
            content = renderChildren(children, style: style)
        } else {
            content = AnyView(Color.clear)
        }
        if element.role == "text", let children = element.children {
            let parts = children.compactMap { child -> String? in
                if case .text(let text) = child { return text.parts.map(exprText).joined() }
                return nil
            }
            if !parts.isEmpty { content = AnyView(Text(parts.joined())) }
        }
        return applyFrameAndLayoutModifiers(content, style: style)
    }

    func applyTextStyle(_ input: AnyView, style: ComputedStyle) -> AnyView {
        var view = input
        if style.keyword("fontStyle", default: "normal") == "italic" { view = AnyView(view.italic()) }
        if case .number(let weight)? = style.value("fontWeight"), weight >= 600 { view = AnyView(view.bold()) }
        if style.keyword("textDecorationLine", default: "none") == "underline" { view = AnyView(view.underline()) }
        return applyFrameAndLayoutModifiers(view, style: style)
    }

    func edgePadding(_ style: ComputedStyle, prefix: String) -> EdgeInsets {
        let widthBase = environment.size.width
        let heightBase = environment.size.height
        let start = length("\(prefix)Start", style: style, percentBase: widthBase) ?? 0
        let end = length("\(prefix)End", style: style, percentBase: widthBase) ?? 0
        let rtl = style.writingDirection == "rtl"
        return EdgeInsets(
            top: cg(length("\(prefix)Top", style: style, percentBase: heightBase) ?? 0),
            leading: cg(rtl ? end : start),
            bottom: cg(length("\(prefix)Bottom", style: style, percentBase: heightBase) ?? 0),
            trailing: cg(rtl ? start : end)
        )
    }

    func applyFrameAndLayoutModifiers(_ input: AnyView, style: ComputedStyle) -> AnyView {
        var view = input
        let widthBase = environment.size.width
        let heightBase = environment.size.height
        let width = length("width", style: style, percentBase: widthBase)
        let height = length("height", style: style, percentBase: heightBase)
        let display = style.display
        let fillWidth = width == nil && (display == "block" || display == "grid" || display == "flex" || display == "inline-grid" || display == "inline-flex")
        if width != nil || height != nil {
            view = AnyView(view.frame(width: cg(width), height: cg(height), alignment: .topLeading))
        } else {
            let minWidth = length("minWidth", style: style, percentBase: widthBase)
            let maxWidth = length("maxWidth", style: style, percentBase: widthBase)
            let minHeight = length("minHeight", style: style, percentBase: heightBase)
            let maxHeight = length("maxHeight", style: style, percentBase: heightBase)
            if minWidth != nil || maxWidth != nil || minHeight != nil || maxHeight != nil {
                view = AnyView(view.frame(minWidth: cg(minWidth), maxWidth: cg(maxWidth), minHeight: cg(minHeight), maxHeight: cg(maxHeight), alignment: .topLeading))
            }
        }
        if fillWidth { view = AnyView(view.frame(maxWidth: .infinity, alignment: .topLeading)) }
        let margins = edgePadding(style, prefix: "margin")
        if margins.top != 0 || margins.leading != 0 || margins.bottom != 0 || margins.trailing != 0 { view = AnyView(view.padding(margins)) }
        let paddings = edgePadding(style, prefix: "padding")
        if paddings.top != 0 || paddings.leading != 0 || paddings.bottom != 0 || paddings.trailing != 0 { view = AnyView(view.padding(paddings)) }
        if let background = swiftUIColor(style.color("background", default: nil)) {
            view = AnyView(view.background(background))
        }

        if let borderWidth = length("borderWidth", style: style, percentBase: widthBase), borderWidth > 0,
           let borderColor = swiftUIColor(style.color("borderColor", default: RGBA.black)) {
            view = AnyView(view.overlay(Rectangle().stroke(borderColor, lineWidth: cg(borderWidth))))
        }
        if style.opacity != 1 { view = AnyView(view.opacity(style.opacity)) }
        if case .number(let z)? = style.value("zIndex") { view = AnyView(view.zIndex(z)) }

        if case .transforms(let operations)? = style.value("transform") {
            for operation in operations {
                switch operation {
                case .translate(let x, let y):
                    let dx = length(.length(x), percentBase: widthBase, fontSize: style.fontSize) ?? 0
                    let dy = length(.length(y), percentBase: heightBase, fontSize: style.fontSize) ?? 0
                    view = AnyView(view.offset(x: cg(dx), y: cg(dy)))
                case .scale(let x, let y): view = AnyView(view.scaleEffect(x: x, y: y))
                case .rotate(let degrees): view = AnyView(view.rotationEffect(.degrees(degrees)))
                }
            }
        }

        let position = style.keyword("position", default: "static")
        if position == "relative" {
            let dx = length("left", style: style, percentBase: widthBase) ?? -(length("right", style: style, percentBase: widthBase) ?? 0)
            let dy = length("top", style: style, percentBase: heightBase) ?? -(length("bottom", style: style, percentBase: heightBase) ?? 0)
            if dx != 0 || dy != 0 { view = AnyView(view.offset(x: cg(dx), y: cg(dy))) }
        } else if position == "absolute" || position == "fixed" {
            let dx = length("left", style: style, percentBase: widthBase) ?? 0
            let dy = length("top", style: style, percentBase: heightBase) ?? 0
            if dx != 0 || dy != 0 { view = AnyView(view.offset(x: cg(dx), y: cg(dy))) }
        }
        return view
    }
}
