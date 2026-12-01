import DuiMacModel
import SwiftUI

private func swiftColor(_ color: RGBAColor) -> Color {
    Color(.sRGB, red: color.red, green: color.green, blue: color.blue, opacity: color.alpha)
}

private func roundedPath(rect: CGRect, radii: CornerRadii) -> Path {
    let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
    let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
    let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
    let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
    var path = Path()
    func arc(_ center: CGPoint, _ radius: Double, _ start: Double, _ end: Double) {
        guard radius > 0 else { return }
        let steps = 16
        for index in 0...steps {
            let theta = (start + (end - start) * Double(index) / Double(steps)) * .pi / 180
            path.addLine(to: CGPoint(x: center.x + radius * cos(theta), y: center.y + radius * sin(theta)))
        }
    }
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.addLine(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    arc(CGPoint(x: rect.maxX - tr, y: rect.minY + tr), tr, -90, 0)
    path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    arc(CGPoint(x: rect.maxX - br, y: rect.maxY - br), br, 0, 90)
    path.addLine(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    arc(CGPoint(x: rect.minX + bl, y: rect.maxY - bl), bl, 90, 180)
    path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    arc(CGPoint(x: rect.minX + tl, y: rect.minY + tl), tl, 180, 270)
    path.closeSubpath()
    return path
}
private struct NativeBoxPaint: View {
    let style: NativeStyle

    var body: some View {
        Canvas { context, size in
            let rect = CGRect(origin: .zero, size: size)
            guard rect.width > 0, rect.height > 0 else { return }
            let shape = roundedPath(rect: rect, radii: style.radii)
            if let fill = style.background {
                context.fill(shape, with: .color(swiftColor(fill)))
            }
            if let border = style.borders.top { context.fill(Path(CGRect(x: rect.minX, y: rect.minY, width: rect.width, height: border.width)), with: .color(swiftColor(border.color))) }
            if let border = style.borders.right { context.fill(Path(CGRect(x: rect.maxX - border.width, y: rect.minY, width: border.width, height: rect.height)), with: .color(swiftColor(border.color))) }
            if let border = style.borders.bottom { context.fill(Path(CGRect(x: rect.minX, y: rect.maxY - border.width, width: rect.width, height: border.width)), with: .color(swiftColor(border.color))) }
            if let border = style.borders.left { context.fill(Path(CGRect(x: rect.minX, y: rect.minY, width: border.width, height: rect.height)), with: .color(swiftColor(border.color))) }
        }
    }


}

private func cg(_ value: Double?) -> CGFloat? { value.map { CGFloat($0) } }

private func constrained(_ base: Double?, minimum: Double?, maximum: Double?) -> Double? {
    guard let base else { return nil }
    var value = base
    if let minimum { value = max(value, minimum) }
    if let maximum { value = min(value, maximum) }
    return value
}

private func exprText(_ expr: Expr) -> String {
    guard case .literal(let value) = expr, case .string(let text) = value else { return "" }
    return text
}

private struct NativeNode: View {
    let node: ModelNode
    let environment: RenderEnvironment

    var body: some View {
        switch node {
        case .element(let element):
            NativeElement(element: element, environment: environment)
        case .text(let text):
            Text(text.parts.map(exprText).joined())
                .font(.system(size: 14))
        case .placeholder(let placeholder):
            Text(placeholder.reason)
                .font(.system(size: 10))
                .foregroundStyle(Color(red: 0.6, green: 0.3, blue: 0))
                .padding(6)
                .frame(maxWidth: .infinity, minHeight: 44, alignment: .topLeading)
                .background(Color(red: 1, green: 0.97, blue: 0.92))
                .overlay(Rectangle().stroke(Color(red: 0.85, green: 0.45, blue: 0.02), lineWidth: 1))
        case .fragment(let fragment):
            ForEach(Array(fragment.children.enumerated()), id: \.offset) { _, child in
                NativeNode(node: child, environment: environment)
            }
        case .layer(let layer):
            NativeLayerChildren(layer: layer, environment: environment)
        case .unsupported(let unsupported):
            Text("unsupported: \(unsupported.nodeKind)")
                .font(.system(size: 10))
                .foregroundStyle(.orange)
        }
    }
}

private struct NativeLayerChildren: View {
    let layer: LayerNode
    let environment: RenderEnvironment

    var body: some View {
        ForEach(Array(layer.children.enumerated()), id: \.offset) { _, child in
            NativeNode(node: child, environment: environment)
        }
    }
}

private struct NativeElement: View {
    let element: ElementNode
    let environment: RenderEnvironment

    private var style: NativeStyle { NativeStyle(declarations: element.style, environment: environment) }

    var body: some View {
        let current = style
        var content: AnyView
        if element.children.isEmpty {
            content = AnyView(Color.clear)
        } else {
            switch current.keyword("direction", default: "column") {
            case "row":
                content = AnyView(HStack(alignment: .top, spacing: CGFloat(current.columnGap ?? 0)) {
                    ForEach(Array(element.children.enumerated()), id: \.offset) { _, child in
                        NativeNode(node: child, environment: environment)
                    }
                })
            case "overlay":
                content = AnyView(ZStack(alignment: .topLeading) {
                    ForEach(Array(element.children.enumerated()), id: \.offset) { _, child in
                        NativeNode(node: child, environment: environment)
                    }
                })
            default:
                content = AnyView(VStack(alignment: .leading, spacing: CGFloat(current.rowGap ?? 0)) {
                    ForEach(Array(element.children.enumerated()), id: \.offset) { _, child in
                        NativeNode(node: child, environment: environment)
                    }
                })
            }
        }

        content = AnyView(content.padding(EdgeInsets(top: CGFloat(current.paddingTop), leading: CGFloat(current.paddingStart), bottom: CGFloat(current.paddingBottom), trailing: CGFloat(current.paddingEnd))))
        content = AnyView(content.background(NativeBoxPaint(style: current)))
        let constrainedWidth = constrained(current.width, minimum: current.minWidth, maximum: current.maxWidth)
        let constrainedHeight = constrained(current.height, minimum: current.minHeight, maximum: current.maxHeight)
        if current.fillWidth || current.fillHeight {
            content = AnyView(content.frame(
                maxWidth: current.fillWidth ? .infinity : nil,
                maxHeight: current.fillHeight ? .infinity : nil,
                alignment: .topLeading
            ))
        }
        content = AnyView(content.frame(
            width: cg(constrainedWidth),
            height: cg(constrainedHeight),
            alignment: .topLeading
        ))
        content = AnyView(content.padding(EdgeInsets(top: CGFloat(current.marginTop), leading: CGFloat(current.marginStart), bottom: CGFloat(current.marginBottom), trailing: CGFloat(current.marginEnd))))
        let dx = current.left - current.right
        let dy = current.top - current.bottom
        if dx != 0 || dy != 0 {
            content = AnyView(content.offset(x: CGFloat(dx), y: CGFloat(dy)))
        }
        return content
    }
}

public struct SwiftUINativeModelView: View {
    public let model: SourceModel
    public let environment: RenderEnvironment

    public init(model: SourceModel, environment: RenderEnvironment) {
        self.model = model
        self.environment = environment
    }

    public var body: some View {
        Group {
            if let component = model.components.first, case .element(let root) = component.root {
                NativeElement(element: root, environment: environment)
            }
        }
        .frame(width: environment.viewportWidth, height: environment.viewportHeight, alignment: .topLeading)
        .background(rootBackground)
    }

    private var rootBackground: Color {
        // CSS root-background propagation: the root element background paints the canvas.
        guard let component = model.components.first, case .element(let root) = component.root else { return Color.white }
        let style = NativeStyle(declarations: root.style, environment: environment)
        guard let fill = style.background else { return Color.white }
        return swiftColor(fill)
    }
}
