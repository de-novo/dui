import AppKit
import CoreText
import DuiMacModel
import Foundation

public final class AppKitSceneView: NSView {
    public var scene: RenderScene? {
        didSet { needsDisplay = true }
    }

    public override var isFlipped: Bool { true }

    public override func draw(_ dirtyRect: NSRect) {
        guard let scene else { return }
        scene.background.nsColor.setFill()
        dirtyRect.fill()
        for primitive in scene.primitives {
            switch primitive {
            case .box(let box): draw(box)
            case .text(let text): draw(text)
            case .placeholder(let placeholder): draw(placeholder)
            }
        }
    }

    private func withPrimitiveState(_ transform: Affine2D, clip: CGRect?, opacity: Double, drawBody: () -> Void) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.saveGState()
        if let clip {
            context.clip(to: clip)
        }
        context.concatenate(transform.cg)
        context.setAlpha(opacity)
        drawBody()
        context.restoreGState()
    }

    private func draw(_ box: BoxPrimitive) {
        withPrimitiveState(box.transform, clip: box.clip, opacity: box.opacity) {
            for shadow in box.shadows where !shadow.inset {
                drawShadow(shadow, box: box)
            }
            let path = bezierPath(rect: box.frame, radii: box.radii)
            if let fill = box.fill {
                fill.nsColor.setFill()
                path.fill()
            }
            if let dots = box.dotPattern {
                drawDots(dots, in: box.frame)
            }
            if let blur = box.backdropBlur {
                // A material-like translucent surface is painted beneath the content. The exact
                // backdrop convolution is reported by the harness separately when it cannot be proven.
                RGBAColor(red: 1, green: 1, blue: 1, alpha: min(0.75, 0.18 + blur / 80)).nsColor.setFill()
                path.fill()
            }
            drawBorders(box)
            if box.role == "image" {
                drawImageGlyph(in: box.frame)
            }
            if box.horizontalScrollbar {
                drawScrollbar(track: CGRect(x: box.frame.minX + 2, y: box.frame.maxY - 9, width: box.frame.width - 12, height: 7), horizontal: true)
            }
            if box.verticalScrollbar {
                drawScrollbar(track: CGRect(x: box.frame.maxX - 9, y: box.frame.minY + 2, width: 7, height: box.frame.height - 12), horizontal: false)
            }
            for shadow in box.shadows where shadow.inset {
                drawInsetShadow(shadow, box: box)
            }
        }
    }

    private func drawShadow(_ shadow: ShadowSpec, box: BoxPrimitive) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.saveGState()
        let shadowRect = box.frame.insetBy(dx: -shadow.spread, dy: -shadow.spread).offsetBy(dx: shadow.x, dy: shadow.y)
        context.setShadow(offset: .zero, blur: shadow.blur, color: shadow.color.nsColor.cgColor)
        shadow.color.nsColor.setFill()
        bezierPath(rect: shadowRect, radii: box.radii).fill()
        context.restoreGState()
    }

    private func drawInsetShadow(_ shadow: ShadowSpec, box: BoxPrimitive) {
        guard let context = NSGraphicsContext.current?.cgContext else { return }
        context.saveGState()
        bezierPath(rect: box.frame, radii: box.radii).addClip()
        let shadowRect = box.frame.insetBy(dx: shadow.spread, dy: shadow.spread).offsetBy(dx: shadow.x, dy: shadow.y)
        context.setShadow(offset: .zero, blur: shadow.blur, color: shadow.color.nsColor.cgColor)
        shadow.color.multipliedAlpha(0.65).nsColor.setStroke()
        let path = bezierPath(rect: shadowRect, radii: box.radii)
        path.lineWidth = max(1, shadow.blur / 2 + abs(shadow.x) + abs(shadow.y))
        path.stroke()
        context.restoreGState()
    }

    private func drawDots(_ pattern: DotPattern, in rect: CGRect) {
        pattern.color.nsColor.setFill()
        guard pattern.tileWidth > 0, pattern.tileHeight > 0 else { return }
        var y = rect.minY + pattern.tileHeight / 2
        while y < rect.maxY {
            var x = rect.minX + pattern.tileWidth / 2
            while x < rect.maxX {
                let dot = CGRect(x: x - pattern.radius, y: y - pattern.radius, width: pattern.radius * 2, height: pattern.radius * 2)
                NSBezierPath(ovalIn: dot).fill()
                x += pattern.tileWidth
            }
            y += pattern.tileHeight
        }
    }

    private func drawBorders(_ box: BoxPrimitive) {
        if let top = box.borders.top {
            drawEdge(top, from: CGPoint(x: box.frame.minX, y: box.frame.minY + top.width / 2), to: CGPoint(x: box.frame.maxX, y: box.frame.minY + top.width / 2), rect: box.frame)
        }
        if let right = box.borders.right {
            drawEdge(right, from: CGPoint(x: box.frame.maxX - right.width / 2, y: box.frame.minY), to: CGPoint(x: box.frame.maxX - right.width / 2, y: box.frame.maxY), rect: box.frame)
        }
        if let bottom = box.borders.bottom {
            drawEdge(bottom, from: CGPoint(x: box.frame.minX, y: box.frame.maxY - bottom.width / 2), to: CGPoint(x: box.frame.maxX, y: box.frame.maxY - bottom.width / 2), rect: box.frame)
        }
        if let left = box.borders.left {
            drawEdge(left, from: CGPoint(x: box.frame.minX + left.width / 2, y: box.frame.minY), to: CGPoint(x: box.frame.minX + left.width / 2, y: box.frame.maxY), rect: box.frame)
        }
    }

    private func drawEdge(_ edge: BorderEdge, from: CGPoint, to: CGPoint, rect: CGRect) {
        func stroke(_ color: RGBAColor, width: Double, dash: [CGFloat]? = nil, phase: CGFloat = 0, offsetStart: CGPoint, offsetEnd: CGPoint) {
            let path = NSBezierPath()
            path.move(to: offsetStart)
            path.line(to: offsetEnd)
            path.lineWidth = width
            if let dash { path.setLineDash(dash, count: dash.count, phase: phase) }
            color.nsColor.setStroke()
            path.stroke()
        }
        switch edge.style {
        case "dashed":
            stroke(edge.color, width: edge.width, dash: [edge.width * 3, edge.width * 2], offsetStart: from, offsetEnd: to)
        case "dotted":
            let path = NSBezierPath()
            path.move(to: from)
            path.line(to: to)
            path.lineWidth = edge.width
            path.lineCapStyle = .round
            path.setLineDash([0.1, edge.width * 1.7], count: 2, phase: 0)
            edge.color.nsColor.setStroke()
            path.stroke()
        case "double":
            let third = edge.width / 3
            stroke(edge.color, width: third, offsetStart: from, offsetEnd: to)
            let dx = from.x == to.x ? (from.x < rect.midX ? -edge.width / 3 : edge.width / 3) : 0
            let dy = from.y == to.y ? (from.y < rect.midY ? -edge.width / 3 : edge.width / 3) : 0
            stroke(edge.color, width: third, offsetStart: CGPoint(x: from.x + dx, y: from.y + dy), offsetEnd: CGPoint(x: to.x + dx, y: to.y + dy))
        case "groove", "ridge", "inset", "outset":
            let dark = RGBAColor(red: edge.color.red * 0.35, green: edge.color.green * 0.35, blue: edge.color.blue * 0.35, alpha: edge.color.alpha)
            let light = RGBAColor(red: min(1, edge.color.red + 0.55), green: min(1, edge.color.green + 0.55), blue: min(1, edge.color.blue + 0.55), alpha: edge.color.alpha)
            let firstLight = edge.style == "ridge" || edge.style == "outset"
            let half = max(1, edge.width / 2)
            stroke(firstLight ? light : dark, width: half, offsetStart: from, offsetEnd: to)
            let inwardX = from.x == to.x ? (from.x < rect.midX ? half : -half) : 0
            let inwardY = from.y == to.y ? (from.y < rect.midY ? half : -half) : 0
            stroke(firstLight ? dark : light, width: half, offsetStart: CGPoint(x: from.x + inwardX, y: from.y + inwardY), offsetEnd: CGPoint(x: to.x + inwardX, y: to.y + inwardY))
        default:
            stroke(edge.color, width: edge.width, offsetStart: from, offsetEnd: to)
        }
    }

    private func drawScrollbar(track: CGRect, horizontal: Bool) {
        RGBAColor(hex: "#e5e5ea")!.nsColor.setFill()
        NSBezierPath(roundedRect: track, xRadius: 3, yRadius: 3).fill()
        let thumb: CGRect
        if horizontal {
            thumb = CGRect(x: track.minX + 1, y: track.minY + 1, width: max(18, track.width * 0.35), height: track.height - 2)
        } else {
            thumb = CGRect(x: track.minX + 1, y: track.minY + 1, width: track.width - 2, height: max(18, track.height * 0.35))
        }
        RGBAColor(hex: "#8e8e93")!.nsColor.setFill()
        NSBezierPath(roundedRect: thumb, xRadius: 3, yRadius: 3).fill()
    }

    private func drawImageGlyph(in rect: CGRect) {
        guard rect.width > 12, rect.height > 12 else { return }
        RGBAColor(hex: "#ffffff")!.nsColor.setStroke()
        RGBAColor(hex: "#ffffff")!.nsColor.setFill()
        let sun = CGRect(x: rect.minX + rect.width * 0.62, y: rect.minY + rect.height * 0.18, width: rect.width * 0.13, height: rect.width * 0.13)
        NSBezierPath(ovalIn: sun).fill()
        let path = NSBezierPath()
        path.lineWidth = max(1.5, rect.width / 30)
        path.move(to: CGPoint(x: rect.minX + rect.width * 0.15, y: rect.minY + rect.height * 0.78))
        path.line(to: CGPoint(x: rect.minX + rect.width * 0.38, y: rect.minY + rect.height * 0.48))
        path.line(to: CGPoint(x: rect.minX + rect.width * 0.53, y: rect.minY + rect.height * 0.66))
        path.line(to: CGPoint(x: rect.minX + rect.width * 0.68, y: rect.minY + rect.height * 0.42))
        path.line(to: CGPoint(x: rect.minX + rect.width * 0.88, y: rect.minY + rect.height * 0.78))
        path.stroke()
    }

    private func draw(_ text: TextPrimitive) {
        for line in text.lines {
            draw(line)
        }
    }

    private func draw(_ line: TextLinePrimitive) {
        withPrimitiveState(line.transform, clip: line.clip, opacity: line.opacity) {
            let ctFont = TextEngine.makeCTFont(line.font)
            let attributes: [NSAttributedString.Key: Any] = [
                .font: ctFont,
                .foregroundColor: line.color.nsColor,
                .kern: line.letterSpacing,
            ]
            if line.wordSpacing > 0 {
                var x = line.frame.minX
                for word in line.text.split(separator: " ", omittingEmptySubsequences: false) {
                    let part = String(word)
                    NSAttributedString(string: part, attributes: attributes).draw(at: CGPoint(x: x, y: line.frame.minY))
                    x += TextEngine.measure(part, font: line.font, letterSpacing: line.letterSpacing).width + line.wordSpacing + TextEngine.measure(" ", font: line.font, letterSpacing: line.letterSpacing).width
                }
            } else {
                NSAttributedString(string: line.text, attributes: attributes).draw(at: line.frame.origin)
            }
            if let decoration = line.decoration {
                drawDecoration(decoration, line: line)
            }
        }
    }

    private func drawDecoration(_ decoration: String, line: TextLinePrimitive) {
        let measured = TextEngine.measure(line.text, font: line.font, letterSpacing: line.letterSpacing).width
        let thickness = max(1, line.font.size / 14)
        let y: Double
        switch decoration {
        case "underline": y = line.frame.minY + line.font.size * 0.92
        case "overline": y = line.frame.minY + max(1, line.font.size * 0.06)
        case "line-through": y = line.frame.minY + line.font.size * 0.52
        default: return
        }
        let path = NSBezierPath()
        path.lineWidth = thickness
        path.move(to: CGPoint(x: line.frame.minX, y: y))
        path.line(to: CGPoint(x: line.frame.minX + measured + max(0, line.frame.width - measured), y: y))
        line.color.nsColor.setStroke()
        path.stroke()
    }

    private func draw(_ placeholder: PlaceholderPrimitive) {
        withPrimitiveState(placeholder.transform, clip: placeholder.clip, opacity: placeholder.opacity) {
            let rect = placeholder.frame
            RGBAColor(hex: "#f4f4f4")!.nsColor.setFill()
            rect.fill()
            let border = NSBezierPath(rect: rect)
            border.lineWidth = 1
            border.setLineDash([3, 2], count: 2, phase: 0)
            RGBAColor(hex: "#777777")!.nsColor.setStroke()
            border.stroke()
            let font = FontSpec(size: 9, weight: 500)
            let attributes: [NSAttributedString.Key: Any] = [
                .font: TextEngine.makeCTFont(font),
                .foregroundColor: RGBAColor(hex: "#555555")!.nsColor,
            ]
            NSAttributedString(string: placeholder.label, attributes: attributes).draw(at: CGPoint(x: rect.minX + 3, y: rect.minY + 3))
        }
    }

    private func bezierPath(rect: CGRect, radii: CornerRadii) -> NSBezierPath {
        let tl = min(radii.topLeft, min(rect.width, rect.height) / 2)
        let tr = min(radii.topRight, min(rect.width, rect.height) / 2)
        let br = min(radii.bottomRight, min(rect.width, rect.height) / 2)
        let bl = min(radii.bottomLeft, min(rect.width, rect.height) / 2)
        if tl == tr, tr == br, br == bl {
            if tl == 0 { return NSBezierPath(rect: rect) }
            return NSBezierPath(roundedRect: rect, xRadius: tl, yRadius: tl)
        }
        let path = NSBezierPath()
        let k = 0.5522847498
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
            path.curve(to: CGPoint(x: rect.minX + tl, y: rect.minY), controlPoint1: CGPoint(x: rect.minX, y: rect.minY + tl - tl * k), controlPoint2: CGPoint(x: rect.minX + tl - tl * k, y: rect.minY))
        }
        path.close()
        return path
    }
}

public enum DuiAppKitRenderer {
    public static func makeView(scene: RenderScene) -> NSView {
        let view = AppKitSceneView(frame: CGRect(x: 0, y: 0, width: scene.width, height: scene.height))
        view.scene = scene
        return view
    }
}
