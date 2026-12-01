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

private struct NativeElement: View {
    let element: ElementNode
    let environment: RenderEnvironment

    private var style: NativeStyle { NativeStyle(declarations: element.style, environment: environment) }

    var body: some View {
        let current = style
        let childElements = element.children.compactMap { child -> ElementNode? in
            if case .element(let childElement) = child { return childElement }
            return nil
        }
        var content: AnyView
        if childElements.isEmpty {
            content = AnyView(Color.clear)
        } else {
            switch current.keyword("direction", default: "column") {
            case "row":
                content = AnyView(HStack(alignment: .top, spacing: CGFloat(current.columnGap ?? 0)) {
                    ForEach(Array(childElements.enumerated()), id: \.offset) { _, child in
                        NativeElement(element: child, environment: environment)
                    }
                })
            case "overlay":
                content = AnyView(ZStack(alignment: .topLeading) {
                    ForEach(Array(childElements.enumerated()), id: \.offset) { _, child in
                        NativeElement(element: child, environment: environment)
                    }
                })
            default:
                content = AnyView(VStack(alignment: .leading, spacing: CGFloat(current.rowGap ?? 0)) {
                    ForEach(Array(childElements.enumerated()), id: \.offset) { _, child in
                        NativeElement(element: child, environment: environment)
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
        if !current.unresolvedProperties.isEmpty {
            content = AnyView(content.overlay(alignment: .topLeading) {
                Canvas { context, size in
                    let width = min(max(80, size.width - 4), 150)
                    let rect = CGRect(x: 2, y: 2, width: width, height: 16)
                    context.fill(Path(rect), with: .color(Color(red: 244/255, green: 244/255, blue: 244/255)))
                    context.stroke(Path(rect), with: .color(Color(red: 119/255, green: 119/255, blue: 119/255)), lineWidth: 1)
                    if let property = current.unresolvedProperties.first {
                        context.draw(Text("unresolved: \(property)").font(.system(size: 8)), at: CGPoint(x: 5, y: 10), anchor: .leading)
                    }
                }
            })
        }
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
        .background(Color.white)
    }
}
