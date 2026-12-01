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
    if tl == tr, tr == br, br == bl { return Path(roundedRect: rect, cornerRadius: tl) }
    var path = Path()
    let k = 0.5522847498
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.addLine(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    if tr > 0 { path.addCurve(to: CGPoint(x: rect.maxX, y: rect.minY + tr), control1: CGPoint(x: rect.maxX - tr + tr * k, y: rect.minY), control2: CGPoint(x: rect.maxX, y: rect.minY + tr - tr * k)) }
    path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    if br > 0 { path.addCurve(to: CGPoint(x: rect.maxX - br, y: rect.maxY), control1: CGPoint(x: rect.maxX, y: rect.maxY - br + br * k), control2: CGPoint(x: rect.maxX - br + br * k, y: rect.maxY)) }
    path.addLine(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    if bl > 0 { path.addCurve(to: CGPoint(x: rect.minX, y: rect.maxY - bl), control1: CGPoint(x: rect.minX + bl - bl * k, y: rect.maxY), control2: CGPoint(x: rect.minX, y: rect.maxY - bl + bl * k)) }
    path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    if tl > 0 { path.addCurve(to: CGPoint(x: rect.minX + tl, y: rect.minY), control1: CGPoint(x: rect.minX, y: rect.minY + tl - tl * k), control2: CGPoint(x: rect.minX, y: rect.minY + tl - tl * k)) }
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
        content = AnyView(content.frame(
            width: cg(current.width),
            height: cg(current.height),
            alignment: .topLeading
        ))
        if current.minWidth != nil || current.maxWidth != nil || current.minHeight != nil || current.maxHeight != nil || current.fillWidth || current.fillHeight {
            content = AnyView(content.frame(
                minWidth: current.fillWidth ? 0 : cg(current.minWidth),
                maxWidth: current.fillWidth ? .infinity : cg(current.maxWidth),
                minHeight: current.fillHeight ? 0 : cg(current.minHeight),
                maxHeight: current.fillHeight ? .infinity : cg(current.maxHeight),
                alignment: .topLeading
            ))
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
