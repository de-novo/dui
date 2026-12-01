import DuiMacModel
import SwiftUI

public struct SwiftUISceneView: View {
    public let scene: RenderScene

    public init(scene: RenderScene) {
        self.scene = scene
    }

    public var body: some View {
        Canvas { context, _ in
            let background = Path(CGRect(x: 0, y: 0, width: scene.width, height: scene.height))
            context.fill(background, with: .color(swiftUIColor(scene.background)))
            for primitive in scene.primitives {
                switch primitive {
                case .box(let box): draw(box, in: context)
                case .text(let text): draw(text, in: context)
                case .placeholder(let placeholder): draw(placeholder, in: context)
                }
            }
        }
        .frame(width: scene.width, height: scene.height)
    }

    private func prepared(_ context: GraphicsContext, transform: Affine2D, clip: CGRect?, opacity: Double) -> GraphicsContext {
        var copy = context
        if let clip {
            copy.clip(to: Path(clip))
        }
        copy.concatenate(transform.cg)
        copy.opacity *= opacity
        return copy
    }

    private func draw(_ box: BoxPrimitive, in context: GraphicsContext) {
        var local = prepared(context, transform: box.transform, clip: box.clip, opacity: box.opacity)
        let shape = roundedPath(rect: box.frame, radii: box.radii)
        for shadow in box.shadows where !shadow.inset {
            var shadowContext = local
            shadowContext.addFilter(.shadow(color: swiftUIColor(shadow.color), radius: shadow.blur, x: shadow.x, y: shadow.y))
            let spreadRect = box.frame.insetBy(dx: -shadow.spread, dy: -shadow.spread)
            shadowContext.fill(roundedPath(rect: spreadRect, radii: box.radii), with: .color(swiftUIColor(box.fill ?? RGBAColor(red: 0, green: 0, blue: 0, alpha: 0))))
        }
        if let fill = box.fill {
            local.fill(shape, with: .color(swiftUIColor(fill)))
        }
        if let dots = box.dotPattern {
            drawDots(dots, in: box.frame, context: &local)
        }
        if let blur = box.backdropBlur {
            local.fill(shape, with: .color(swiftUIColor(RGBAColor(red: 1, green: 1, blue: 1, alpha: min(0.75, 0.18 + blur / 80)))))
        }
        drawBorders(box, context: &local)
        if box.role == "image" {
            drawImageGlyph(in: box.frame, context: &local)
        }
        if box.horizontalScrollbar {
            drawScrollbar(CGRect(x: box.frame.minX + 2, y: box.frame.maxY - 9, width: box.frame.width - 12, height: 7), horizontal: true, context: &local)
        }
        if box.verticalScrollbar {
            drawScrollbar(CGRect(x: box.frame.maxX - 9, y: box.frame.minY + 2, width: 7, height: box.frame.height - 12), horizontal: false, context: &local)
        }
        for shadow in box.shadows where shadow.inset {
            var insetContext = local
            insetContext.clip(to: shape)
            insetContext.addFilter(.shadow(color: swiftUIColor(shadow.color), radius: shadow.blur, x: -shadow.x, y: -shadow.y))
            insetContext.stroke(shape, with: .color(swiftUIColor(shadow.color)), lineWidth: max(1, shadow.blur / 2 + abs(shadow.x) + abs(shadow.y)))
        }
    }

    private func drawDots(_ pattern: DotPattern, in rect: CGRect, context: inout GraphicsContext) {
        guard pattern.tileWidth > 0, pattern.tileHeight > 0 else { return }
        var y = rect.minY + pattern.tileHeight / 2
        while y < rect.maxY {
            var x = rect.minX + pattern.tileWidth / 2
            while x < rect.maxX {
                let dot = CGRect(x: x - pattern.radius, y: y - pattern.radius, width: pattern.radius * 2, height: pattern.radius * 2)
                context.fill(Path(ellipseIn: dot), with: .color(swiftUIColor(pattern.color)))
                x += pattern.tileWidth
            }
            y += pattern.tileHeight
        }
    }

    private func drawBorders(_ box: BoxPrimitive, context: inout GraphicsContext) {
        if let edge = box.borders.top {
            drawEdge(edge, from: CGPoint(x: box.frame.minX, y: box.frame.minY + edge.width / 2), to: CGPoint(x: box.frame.maxX, y: box.frame.minY + edge.width / 2), rect: box.frame, context: &context)
        }
        if let edge = box.borders.right {
            drawEdge(edge, from: CGPoint(x: box.frame.maxX - edge.width / 2, y: box.frame.minY), to: CGPoint(x: box.frame.maxX - edge.width / 2, y: box.frame.maxY), rect: box.frame, context: &context)
        }
        if let edge = box.borders.bottom {
            drawEdge(edge, from: CGPoint(x: box.frame.minX, y: box.frame.maxY - edge.width / 2), to: CGPoint(x: box.frame.maxX, y: box.frame.maxY - edge.width / 2), rect: box.frame, context: &context)
        }
        if let edge = box.borders.left {
            drawEdge(edge, from: CGPoint(x: box.frame.minX + edge.width / 2, y: box.frame.minY), to: CGPoint(x: box.frame.minX + edge.width / 2, y: box.frame.maxY), rect: box.frame, context: &context)
        }
    }

    private func drawEdge(_ edge: BorderEdge, from: CGPoint, to: CGPoint, rect: CGRect, context: inout GraphicsContext) {
        func linePath(_ start: CGPoint, _ end: CGPoint) -> Path {
            var path = Path()
            path.move(to: start)
            path.addLine(to: end)
            return path
        }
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

    private func drawScrollbar(_ track: CGRect, horizontal: Bool, context: inout GraphicsContext) {
        context.fill(Path(roundedRect: track, cornerRadius: 3), with: .color(swiftUIColor(RGBAColor(hex: "#e5e5ea")!)))
        let thumb: CGRect
        if horizontal {
            thumb = CGRect(x: track.minX + 1, y: track.minY + 1, width: max(18, track.width * 0.35), height: track.height - 2)
        } else {
            thumb = CGRect(x: track.minX + 1, y: track.minY + 1, width: track.width - 2, height: max(18, track.height * 0.35))
        }
        context.fill(Path(roundedRect: thumb, cornerRadius: 3), with: .color(swiftUIColor(RGBAColor(hex: "#8e8e93")!)))
    }

    private func drawImageGlyph(in rect: CGRect, context: inout GraphicsContext) {
        guard rect.width > 12, rect.height > 12 else { return }
        let white = swiftUIColor(RGBAColor(hex: "#ffffff")!)
        let sun = CGRect(x: rect.minX + rect.width * 0.62, y: rect.minY + rect.height * 0.18, width: rect.width * 0.13, height: rect.width * 0.13)
        context.fill(Path(ellipseIn: sun), with: .color(white))
        var path = Path()
        path.move(to: CGPoint(x: rect.minX + rect.width * 0.15, y: rect.minY + rect.height * 0.78))
        path.addLine(to: CGPoint(x: rect.minX + rect.width * 0.38, y: rect.minY + rect.height * 0.48))
        path.addLine(to: CGPoint(x: rect.minX + rect.width * 0.53, y: rect.minY + rect.height * 0.66))
        path.addLine(to: CGPoint(x: rect.minX + rect.width * 0.68, y: rect.minY + rect.height * 0.42))
        path.addLine(to: CGPoint(x: rect.minX + rect.width * 0.88, y: rect.minY + rect.height * 0.78))
        context.stroke(path, with: .color(white), lineWidth: max(1.5, rect.width / 30))
    }

    private func draw(_ text: TextPrimitive, in context: GraphicsContext) {
        for line in text.lines {
            var local = prepared(context, transform: line.transform, clip: line.clip, opacity: line.opacity)
            if line.wordSpacing > 0 {
                var x = line.frame.minX
                for word in line.text.split(separator: " ", omittingEmptySubsequences: false) {
                    let part = String(word)
                    drawSwiftUIText(part, line: line, at: CGPoint(x: x, y: line.frame.minY), context: &local)
                    x += TextEngine.measure(part, font: line.font, letterSpacing: line.letterSpacing).width + line.wordSpacing + TextEngine.measure(" ", font: line.font, letterSpacing: line.letterSpacing).width
                }
            } else {
                drawSwiftUIText(line.text, line: line, at: line.frame.origin, context: &local)
            }
            if let decoration = line.decoration {
                drawDecoration(decoration, line: line, context: &local)
            }
        }
    }

    private func drawSwiftUIText(_ string: String, line: TextLinePrimitive, at point: CGPoint, context: inout GraphicsContext) {
        var text = Text(string)
            .font(swiftUIFont(line.font))
            .foregroundColor(swiftUIColor(line.color))
            .tracking(line.letterSpacing)
        if line.font.italic {
            text = text.italic()
        }
        context.draw(text, at: point, anchor: .topLeading)
    }

    private func drawDecoration(_ decoration: String, line: TextLinePrimitive, context: inout GraphicsContext) {
        let measured = TextEngine.measure(line.text, font: line.font, letterSpacing: line.letterSpacing).width
        let thickness = max(1, line.font.size / 14)
        let y: Double
        switch decoration {
        case "underline": y = line.frame.minY + line.font.size * 0.92
        case "overline": y = line.frame.minY + max(1, line.font.size * 0.06)
        case "line-through": y = line.frame.minY + line.font.size * 0.52
        default: return
        }
        var path = Path()
        path.move(to: CGPoint(x: line.frame.minX, y: y))
        path.addLine(to: CGPoint(x: line.frame.minX + max(measured, line.frame.width), y: y))
        context.stroke(path, with: .color(swiftUIColor(line.color)), lineWidth: thickness)
    }

    private func draw(_ placeholder: PlaceholderPrimitive, in context: GraphicsContext) {
        var local = prepared(context, transform: placeholder.transform, clip: placeholder.clip, opacity: placeholder.opacity)
        let rect = placeholder.frame
        local.fill(Path(rect), with: .color(swiftUIColor(RGBAColor(hex: "#f4f4f4")!)))
        local.stroke(Path(rect), with: .color(swiftUIColor(RGBAColor(hex: "#777777")!)), style: StrokeStyle(lineWidth: 1, dash: [3, 2]))
        let text = Text(placeholder.label)
            .font(.system(size: 9, weight: .medium))
            .foregroundColor(swiftUIColor(RGBAColor(hex: "#555555")!))
        local.draw(text, at: CGPoint(x: rect.minX + 3, y: rect.minY + 3), anchor: .topLeading)
    }

    private func swiftUIColor(_ color: RGBAColor) -> Color {
        Color(.sRGB, red: color.red, green: color.green, blue: color.blue, opacity: color.alpha)
    }

    private func swiftUIFont(_ spec: FontSpec) -> Font {
        let weight: Font.Weight
        switch spec.weight {
        case ..<150: weight = .ultraLight
        case ..<250: weight = .thin
        case ..<350: weight = .light
        case ..<450: weight = .regular
        case ..<550: weight = .medium
        case ..<650: weight = .semibold
        case ..<750: weight = .bold
        case ..<850: weight = .heavy
        default: weight = .black
        }
        for raw in spec.families {
            let family = raw.trimmingCharacters(in: .whitespacesAndNewlines).trimmingCharacters(in: CharacterSet(charactersIn: "\"'"))
            let lowered = family.lowercased()
            if ["system", "system-ui", "sans-serif", "ui-sans-serif"].contains(lowered) {
                return .system(size: spec.size, weight: weight)
            }
            if ["monospace", "ui-monospace", "monospaced"].contains(lowered) {
                return .system(size: spec.size, weight: weight, design: .monospaced)
            }
            if lowered == "serif" {
                return .system(size: spec.size, weight: weight, design: .serif)
            }
            if !family.isEmpty {
                return .custom(family, size: spec.size).weight(weight)
            }
        }
        return .system(size: spec.size, weight: weight)
    }

    private func roundedPath(rect: CGRect, radii: CornerRadii) -> Path {
        let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
        let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
        let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
        let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
        if tl == tr, tr == br, br == bl {
            return Path(roundedRect: rect, cornerRadius: tl)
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
}
