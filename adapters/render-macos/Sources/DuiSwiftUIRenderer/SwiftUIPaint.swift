import DuiMacModel
import SwiftUI

func duiRoundedPath(rect: CGRect, radii: CornerRadii) -> Path {
    let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
    let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
    let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
    let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
    if tl == tr, tr == br, br == bl {
        return Path(roundedRect: rect, cornerRadius: max(0, tl))
    }
    var path = Path()
    let k = 0.5522847498
    path.move(to: CGPoint(x: rect.minX + tl, y: rect.minY))
    path.addLine(to: CGPoint(x: rect.maxX - tr, y: rect.minY))
    if tr > 0 {
        path.addCurve(to: CGPoint(x: rect.maxX, y: rect.minY + tr), control1: CGPoint(x: rect.maxX - tr + tr * k, y: rect.minY), control2: CGPoint(x: rect.maxX, y: rect.minY + tr - tr * k))
    }
    path.addLine(to: CGPoint(x: rect.maxX, y: rect.maxY - br))
    if br > 0 {
        path.addCurve(to: CGPoint(x: rect.maxX - br, y: rect.maxY), control1: CGPoint(x: rect.maxX, y: rect.maxY - br + br * k), control2: CGPoint(x: rect.maxX - br + br * k, y: rect.maxY))
    }
    path.addLine(to: CGPoint(x: rect.minX + bl, y: rect.maxY))
    if bl > 0 {
        path.addCurve(to: CGPoint(x: rect.minX, y: rect.maxY - bl), control1: CGPoint(x: rect.minX + bl - bl * k, y: rect.maxY), control2: CGPoint(x: rect.minX, y: rect.maxY - bl + bl * k))
    }
    path.addLine(to: CGPoint(x: rect.minX, y: rect.minY + tl))
    if tl > 0 {
        path.addCurve(to: CGPoint(x: rect.minX + tl, y: rect.minY), control1: CGPoint(x: rect.minX, y: rect.minY + tl - tl * k), control2: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY))
    }
    path.closeSubpath()
    return path
}

struct SwiftUIBoxVisual {
    var fill: RGBAColor?
    var fillLayers: StyleValue?
    var radii: CornerRadii = CornerRadii()
    var borders: BorderEdges = BorderEdges()
    var dotColor: RGBAColor?
    var dotRadius: Double = 1
    var tileWidth: Double = 8
    var tileHeight: Double = 8
}

struct SwiftUIBoxPaint: View {
    let visual: SwiftUIBoxVisual

    var body: some View {
        Canvas { context, size in
            let rect = CGRect(origin: .zero, size: size)
            guard rect.width > 0, rect.height > 0 else { return }
            let shape = duiRoundedPath(rect: rect, radii: visual.radii)
            if let fill = visual.fill {
                context.fill(shape, with: .color(swiftUIColor(fill)))
            }
            if visual.fillLayers != nil {
                var layered = context
                layered.clip(to: shape)
                layered.withCGContext { cgContext in
                    DuiFillLayers.draw(visual.fillLayers, in: rect, context: cgContext)
                }
            }
            if visual.fillLayers == nil, let dotColor = visual.dotColor {
                drawDots(color: dotColor, in: rect, context: &context)
            }
            drawBorders(in: rect, context: &context)
        }
        .allowsHitTesting(false)
    }

    private func drawDots(color: RGBAColor, in rect: CGRect, context: inout GraphicsContext) {
        guard visual.tileWidth > 0, visual.tileHeight > 0, visual.dotRadius > 0 else { return }
        var y = rect.minY + visual.tileHeight / 2
        while y < rect.maxY {
            var x = rect.minX + visual.tileWidth / 2
            while x < rect.maxX {
                let dot = CGRect(x: x - visual.dotRadius, y: y - visual.dotRadius, width: visual.dotRadius * 2, height: visual.dotRadius * 2)
                context.fill(Path(ellipseIn: dot), with: .color(swiftUIColor(color)))
                x += visual.tileWidth
            }
            y += visual.tileHeight
        }
    }

    private func drawBorders(in rect: CGRect, context: inout GraphicsContext) {
        if let edge = visual.borders.top {
            drawEdge(edge, from: CGPoint(x: rect.minX, y: rect.minY + edge.width / 2), to: CGPoint(x: rect.maxX, y: rect.minY + edge.width / 2), rect: rect, context: &context)
        }
        if let edge = visual.borders.right {
            drawEdge(edge, from: CGPoint(x: rect.maxX - edge.width / 2, y: rect.minY), to: CGPoint(x: rect.maxX - edge.width / 2, y: rect.maxY), rect: rect, context: &context)
        }
        if let edge = visual.borders.bottom {
            drawEdge(edge, from: CGPoint(x: rect.minX, y: rect.maxY - edge.width / 2), to: CGPoint(x: rect.maxX, y: rect.maxY - edge.width / 2), rect: rect, context: &context)
        }
        if let edge = visual.borders.left {
            drawEdge(edge, from: CGPoint(x: rect.minX + edge.width / 2, y: rect.minY), to: CGPoint(x: rect.minX + edge.width / 2, y: rect.maxY), rect: rect, context: &context)
        }
    }

    private func linePath(_ start: CGPoint, _ end: CGPoint) -> Path {
        var path = Path()
        path.move(to: start)
        path.addLine(to: end)
        return path
    }

    private func drawEdge(_ edge: BorderEdge, from: CGPoint, to: CGPoint, rect: CGRect, context: inout GraphicsContext) {
        switch edge.style {
        case "dashed":
            context.stroke(linePath(from, to), with: .color(swiftUIColor(edge.color)), style: StrokeStyle(lineWidth: edge.width, dash: [edge.width * 3, edge.width * 2]))
        case "dotted":
            context.stroke(linePath(from, to), with: .color(swiftUIColor(edge.color)), style: StrokeStyle(lineWidth: edge.width, lineCap: .round, dash: [0.1, edge.width * 1.7]))
        case "double":
            let third = edge.width / 3
            context.stroke(linePath(from, to), with: .color(swiftUIColor(edge.color)), lineWidth: third)
            let dx = from.x == to.x ? (from.x < rect.midX ? -edge.width / 3 : edge.width / 3) : 0
            let dy = from.y == to.y ? (from.y < rect.midY ? -edge.width / 3 : edge.width / 3) : 0
            context.stroke(linePath(CGPoint(x: from.x + dx, y: from.y + dy), CGPoint(x: to.x + dx, y: to.y + dy)), with: .color(swiftUIColor(edge.color)), lineWidth: third)
        case "groove", "ridge", "inset", "outset":
            let dark = RGBAColor(red: edge.color.red * 0.35, green: edge.color.green * 0.35, blue: edge.color.blue * 0.35, alpha: edge.color.alpha)
            let light = RGBAColor(red: min(1, edge.color.red + 0.55), green: min(1, edge.color.green + 0.55), blue: min(1, edge.color.blue + 0.55), alpha: edge.color.alpha)
            let firstLight = edge.style == "ridge" || edge.style == "outset"
            let half = max(1, edge.width / 2)
            context.stroke(linePath(from, to), with: .color(swiftUIColor(firstLight ? light : dark)), lineWidth: half)
            let inwardX = from.x == to.x ? (from.x < rect.midX ? half : -half) : 0
            let inwardY = from.y == to.y ? (from.y < rect.midY ? half : -half) : 0
            context.stroke(linePath(CGPoint(x: from.x + inwardX, y: from.y + inwardY), CGPoint(x: to.x + inwardX, y: to.y + inwardY)), with: .color(swiftUIColor(firstLight ? dark : light)), lineWidth: half)
        default:
            context.stroke(linePath(from, to), with: .color(swiftUIColor(edge.color)), lineWidth: edge.width)
        }
    }
}


struct SwiftUISVGContent: View {
    let document: DuiSVGDocument
    var frameStore: DuiFrameStore?

    var body: some View {
        let image = NSImage(data: Data(document.xml.utf8))
        ZStack(alignment: .topLeading) {
            if let image {
                Image(nsImage: image)
                    .resizable()
                    .frame(width: document.intrinsicSize.width, height: document.intrinsicSize.height)
            }
        }
        .frame(width: document.intrinsicSize.width, height: document.intrinsicSize.height, alignment: .topLeading)
        .background {
            GeometryReader { proxy in
                Color.clear.onAppear {
                    guard let frameStore else { return }
                    let origin = proxy.frame(in: .named("dui-swiftui-root")).origin
                    let base = document.intrinsicSize
                    let actual = proxy.size
                    let scale = min(actual.width / max(0.0001, base.width), actual.height / max(0.0001, base.height))
                    let ox = (actual.width - base.width * scale) / 2
                    let oy = (actual.height - base.height * scale) / 2
                    var frames: [String: CGRect] = [:]
                    for (id, rect) in document.childFrames {
                        frames[id] = CGRect(
                            x: origin.x + ox + rect.minX * scale,
                            y: origin.y + oy + rect.minY * scale,
                            width: rect.width * scale,
                            height: rect.height * scale
                        )
                    }
                    frameStore.update(frames)
                }
            }
        }
    }
}

struct SwiftUIPlaceholderBox: View {
    let reason: String
    var subject: String = "placeholder"
    var dark: Bool = false

    private var ink: Color { swiftUIColor(RGBAColor(hex: dark ? "#d4d4d4" : "#525252")!) }
    private var border: Color { swiftUIColor(RGBAColor(hex: dark ? "#707070" : "#737373")!) }
    private var fill: Color { swiftUIColor(RGBAColor(hex: dark ? "#242424" : "#f5f5f5")!) }
    private var hatch: Color { Color(white: dark ? 1 : 0, opacity: dark ? 0.055 : 0.045) }

    var body: some View {
        ZStack(alignment: .leading) {
            Text(reason)
                .font(.system(size: 11, weight: .regular, design: .monospaced))
                .lineSpacing(4.4)
                .fixedSize(horizontal: true, vertical: true)
                .hidden()
            HStack(spacing: 3) {
                Text("?")
                    .font(.system(size: 9, weight: .regular, design: .monospaced))
                    .frame(width: 12, height: 12)
                    .overlay {
                        Circle().stroke(ink, style: StrokeStyle(lineWidth: 1, dash: [2, 1]))
                    }
                    .opacity(0.82)
                Text(subject.isEmpty ? "placeholder" : subject)
                    .font(.system(size: 11, weight: .regular, design: .monospaced))
                    .lineLimit(1)
                    .truncationMode(.tail)
            }
            .foregroundStyle(ink)
            .padding(EdgeInsets(top: 1, leading: 4, bottom: 1, trailing: 4))
        }
        .padding(EdgeInsets(top: 1, leading: 4, bottom: 1, trailing: 4))
        .background {
            Canvas { context, size in
                let rect = CGRect(origin: .zero, size: size)
                context.fill(Path(rect), with: .color(fill))
                var x = rect.minX - rect.height
                while x < rect.maxX {
                    var hatchPath = Path()
                    hatchPath.move(to: CGPoint(x: x, y: rect.maxY))
                    hatchPath.addLine(to: CGPoint(x: x + rect.height, y: rect.minY))
                    context.stroke(hatchPath, with: .color(hatch), lineWidth: 1)
                    x += 6
                }
            }
        }
        .overlay {
            RoundedRectangle(cornerRadius: 3)
                .stroke(border, style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
        }
        .accessibilityLabel("Unknown placeholder: \(subject.isEmpty ? "placeholder" : subject)")
        .accessibilityHint(reason)
    }
}

struct SwiftUIUnresolvedBadge: View {
    let count: Int
    let details: String

    var body: some View {
        Text("!\(count)")
            .font(.system(size: 9, weight: .regular, design: .monospaced))
            .foregroundStyle(swiftUIColor(RGBAColor(hex: "#9a3412")!))
            .padding(.horizontal, 2)
            .background(swiftUIColor(RGBAColor(hex: "#fff7ed")!))
            .overlay {
                Rectangle()
                    .stroke(swiftUIColor(RGBAColor(hex: "#d97706")!), style: StrokeStyle(lineWidth: 1, dash: [2, 1]))
            }
            .fixedSize()
            .accessibilityLabel("unresolved properties")
            .accessibilityValue(details)
    }
}
