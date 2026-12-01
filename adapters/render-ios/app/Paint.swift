import Foundation
import CoreGraphics
import UIKit

final class Painter {
    let environment: RenderEnvironment

    init(environment: RenderEnvironment) { self.environment = environment }

    func paint(_ box: RenderBox, in context: CGContext) {
        context.saveGState()
        context.setFillColor(UIColor.white.cgColor)
        context.fill(CGRect(x: 0, y: 0, width: environment.size.width, height: environment.size.height))
        paintBox(box, in: context, inheritedOpacity: 1)
        context.restoreGState()
    }

    func applyTransform(for box: RenderBox, to context: CGContext) {
        guard case .transforms(let operations)? = box.style.value("transform") else { return }
        let fontSize = box.style.fontSize
        let relativeX = box.style.length("transformOriginX", percentBase: box.frame.width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? box.frame.width / 2
        let relativeY = box.style.length("transformOriginY", percentBase: box.frame.height, environment: environment, fontSize: fontSize, emBase: fontSize) ?? box.frame.height / 2
        let originX = box.frame.minX + relativeX
        let originY = box.frame.minY + relativeY
        context.translateBy(x: originX, y: originY)
        for operation in operations {
            switch operation {
            case .translate(let x, let y):
                let lengthContext = LengthContext(viewport: environment.size, fontScale: environment.resolvedFontScale, fontSize: fontSize, emBase: fontSize, percentBase: box.frame.width)
                context.translateBy(x: resolveLength(x, context: lengthContext), y: resolveLength(y, context: lengthContext))
            case .scale(let x, let y): context.scaleBy(x: x, y: y)
            case .rotate(let degrees): context.rotate(by: degrees * .pi / 180)
            }
        }
        context.translateBy(x: -originX, y: -originY)
    }

    func paintBox(_ box: RenderBox, in context: CGContext, inheritedOpacity: Double) {
        if box.style.display == "none" { return }
        context.saveGState()
        let opacity = inheritedOpacity * max(0, min(1, box.style.opacity))
        applyTransform(for: box, to: context)

        paintShadow(box, in: context, opacity: opacity)
        paintBackground(box, in: context, opacity: opacity)

        let overflowX = box.style.keyword("overflowX", default: "visible")
        let overflowY = box.style.keyword("overflowY", default: "visible")
        if overflowX == "hidden" || overflowX == "clip" || overflowX == "scroll" || overflowX == "auto" || overflowY == "hidden" || overflowY == "clip" || overflowY == "scroll" || overflowY == "auto" {
            context.clip(to: box.frame)
            context.translateBy(x: -box.scrollOffset.x, y: -box.scrollOffset.y)
        }

        let ordered = box.children.sorted { left, right in
            func zIndex(_ style: ComputedStyle) -> Int {
                if case .number(let value)? = style.value("zIndex") { return Int(value) }
                return 0
            }
            let lz = zIndex(left.style)
            let rz = zIndex(right.style)
            if lz != rz { return lz < rz }
            return left.stackingIndex < right.stackingIndex
        }
        for child in ordered { paintBox(child, in: context, inheritedOpacity: opacity) }
        if overflowX == "hidden" || overflowX == "clip" || overflowX == "scroll" || overflowX == "auto" || overflowY == "hidden" || overflowY == "clip" || overflowY == "scroll" || overflowY == "auto" {
            context.restoreGState()
            context.saveGState()
        }

        paintText(box, in: context, opacity: opacity)
        if !box.style.unresolved.isEmpty { paintUnresolved(Array(box.style.unresolved).sorted().joined(separator: ","), box: box, in: context, opacity: opacity) }
        if let placeholder = box.placeholder { paintPlaceholder(placeholder, box: box, in: context, opacity: opacity) }
        paintBorders(box, in: context, opacity: opacity)
        context.restoreGState()
    }

    func paintShadow(_ box: RenderBox, in context: CGContext, opacity: Double) {
        var shadows: [(x: Double, y: Double, blur: Double, spread: Double, color: RGBA)] = []
        if case .keyword(let text)? = box.style.value("boxShadow"), text != "none" {
            for layer in text.split(separator: ",") {
                var numbers: [Double] = []
                var color: RGBA? = nil
                for part in layer.split(separator: " ") {
                    let token = part.trimmingCharacters(in: .whitespaces)
                    if token.isEmpty || token == "inset" { continue }
                    if token.hasPrefix("#"), let parsed = parseColor(token) { color = parsed }
                    else if let number = Double(token.replacingOccurrences(of: "px", with: "")) { numbers.append(number) }
                }
                if numbers.count >= 2 {
                    shadows.append((numbers[0], numbers[1], numbers.count > 2 ? numbers[2] : 0, numbers.count > 3 ? numbers[3] : 0, color ?? RGBA.black))
                }
            }
        } else if box.style.value("shadowX") != nil || box.style.value("shadowY") != nil || box.style.value("shadowColor") != nil {
            let fontSize = box.style.fontSize
            func length(_ property: String) -> Double {
                box.style.length(property, percentBase: box.frame.width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
            }
            shadows.append((length("shadowX"), length("shadowY"), length("shadowBlur"), length("shadowSpread"), box.style.color("shadowColor", default: RGBA.black) ?? RGBA.black))
        }
        guard !shadows.isEmpty else { return }
        // Draw each outer shadow as a blurred, offset copy of the border-box silhouette.
        for shadow in shadows where shadow.color.alpha > 0 {
            context.saveGState()
            let rect = box.frame.insetBy(dx: -shadow.spread, dy: -shadow.spread).offsetBy(dx: shadow.x, dy: shadow.y)
            context.setFillColor(shadow.color.withAlpha(opacity).cgColor)
            let radius = cornerRadius(box)
            let path = CGPath(roundedRect: rect, cornerWidth: radius, cornerHeight: radius, transform: nil)
            if shadow.blur <= 0.01 {
                context.addPath(path); context.fillPath()
            } else {
                context.setShadow(offset: .zero, blur: shadow.blur, color: shadow.color.withAlpha(opacity).cgColor)
                context.addPath(path); context.fillPath()
            }
            context.restoreGState()
        }
    }

    func paintBackground(_ box: RenderBox, in context: CGContext, opacity: Double) {
        if let color = box.style.color("background", default: nil), color.alpha > 0 {
            context.setFillColor(color.withAlpha(opacity).cgColor)
            context.fill(box.frame)
        }
        if let dotColor = box.style.color("dotColor", default: nil), dotColor.alpha > 0 {
            let fontSize = box.style.fontSize
            let radius = box.style.length("dotRadius", percentBase: box.frame.width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
            let tileW = box.style.length("tileWidth", percentBase: box.frame.width, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 20
            let tileH = box.style.length("tileHeight", percentBase: box.frame.height, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 20
            if radius > 0 && tileW > 0 && tileH > 0 {
                context.setFillColor(dotColor.withAlpha(opacity).cgColor)
                var yy = box.frame.minY
                while yy < box.frame.maxY {
                    var xx = box.frame.minX
                    while xx < box.frame.maxX {
                        context.fillEllipse(in: CGRect(x: xx - radius, y: yy - radius, width: radius * 2, height: radius * 2))
                        xx += tileW
                    }
                    yy += tileH
                }
            }
        }
    }

    func paintText(_ box: RenderBox, in context: CGContext, opacity: Double) {
        guard !box.textRuns.isEmpty else { return }
        let fontSize = box.style.fontSize
        let font = fontFor(style: box.style, size: fontSize)
        let color = box.style.color("color", default: RGBA.black) ?? RGBA.black
        let spacing = box.style.length("letterSpacing", percentBase: fontSize, environment: environment, fontSize: fontSize, emBase: fontSize) ?? 0
        context.saveGState()
        UIGraphicsPushContext(context)
        for run in box.textRuns {
            let attributes: [NSAttributedString.Key: Any] = [
                .font: font,
                .foregroundColor: UIColor(cgColor: color.withAlpha(opacity).cgColor),
                .kern: spacing,
            ]
            let baselineAdjust = font.ascender + (run.frame.height - font.ascender + font.descender) / 2
            NSAttributedString(string: run.text, attributes: attributes).draw(at: CGPoint(x: run.frame.minX, y: run.frame.minY + baselineAdjust - font.ascender))
            let lineColor = color.withAlpha(opacity).cgColor
            context.setStrokeColor(lineColor)
            context.setLineWidth(max(1, fontSize / 16))
            switch box.style.keyword("textDecorationLine", default: "none") {
            case "underline":
                let yy = run.frame.minY + baselineAdjust + max(1, fontSize * 0.08)
                context.move(to: CGPoint(x: run.frame.minX, y: yy)); context.addLine(to: CGPoint(x: run.frame.maxX, y: yy)); context.strokePath()
            case "overline":
                let yy = run.frame.minY + max(1, fontSize * 0.08)
                context.move(to: CGPoint(x: run.frame.minX, y: yy)); context.addLine(to: CGPoint(x: run.frame.maxX, y: yy)); context.strokePath()
            case "line-through":
                let yy = run.frame.minY + baselineAdjust - fontSize * 0.25
                context.move(to: CGPoint(x: run.frame.minX, y: yy)); context.addLine(to: CGPoint(x: run.frame.maxX, y: yy)); context.strokePath()
            default: break
            }
        }
        UIGraphicsPopContext()
        context.restoreGState()
    }

    func paintUnresolved(_ text: String, box: RenderBox, in context: CGContext, opacity: Double) {
        context.saveGState()
        let magenta = parseColor("#ff00aa") ?? RGBA.black
        context.setStrokeColor(magenta.withAlpha(opacity).cgColor)
        context.setLineWidth(1)
        context.stroke(box.frame.insetBy(dx: 0.5, dy: 0.5))
        context.setFillColor(magenta.withAlpha(opacity).cgColor)
        context.fill(CGRect(x: box.frame.minX, y: box.frame.minY, width: min(24, box.frame.width), height: min(4, box.frame.height)))
        UIGraphicsPushContext(context)
        let attributes: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 8), .foregroundColor: UIColor(cgColor: magenta.cgColor)]
        NSAttributedString(string: "unresolved", attributes: attributes).draw(at: CGPoint(x: box.frame.minX + 2, y: box.frame.minY + 4))
        UIGraphicsPopContext()
        context.restoreGState()
    }

    func paintPlaceholder(_ text: String, box: RenderBox, in context: CGContext, opacity: Double) {
        context.saveGState()
        context.setStrokeColor(parseColor("#ff00aa")!.withAlpha(opacity).cgColor)
        context.setLineWidth(1)
        context.stroke(box.frame.insetBy(dx: 0.5, dy: 0.5))
        UIGraphicsPushContext(context)
        let attributes: [NSAttributedString.Key: Any] = [.font: UIFont.systemFont(ofSize: 10), .foregroundColor: UIColor.systemPink]
        NSAttributedString(string: "unresolved: \(text)", attributes: attributes).draw(in: box.frame.insetBy(dx: 3, dy: 3))
        UIGraphicsPopContext()
        context.restoreGState()
    }

    func cornerRadius(_ box: RenderBox) -> Double {
        box.style.length("borderRadius", percentBase: box.frame.width, environment: environment, fontSize: box.style.fontSize, emBase: box.style.fontSize) ?? 0
    }

    func paintBorders(_ box: RenderBox, in context: CGContext, opacity: Double) {
        let commonColor = box.style.color("borderColor", default: RGBA.black) ?? RGBA.black
        let commonStyle = box.style.keyword("borderStyle", default: "none")
        let edges: [(name: String, width: Double, color: RGBA, style: String, from: CGPoint, to: CGPoint)] = [
            ("Top", box.border.top, box.style.color("borderTopColor", default: commonColor) ?? commonColor, box.style.keyword("borderTopStyle", default: commonStyle), box.frame.origin, CGPoint(x: box.frame.maxX, y: box.frame.minY)),
            ("Right", box.border.right, box.style.color("borderRightColor", default: commonColor) ?? commonColor, box.style.keyword("borderRightStyle", default: commonStyle), CGPoint(x: box.frame.maxX, y: box.frame.minY), CGPoint(x: box.frame.maxX, y: box.frame.maxY)),
            ("Bottom", box.border.bottom, box.style.color("borderBottomColor", default: commonColor) ?? commonColor, box.style.keyword("borderBottomStyle", default: commonStyle), CGPoint(x: box.frame.maxX, y: box.frame.maxY), CGPoint(x: box.frame.minX, y: box.frame.maxY)),
            ("Left", box.border.left, box.style.color("borderLeftColor", default: commonColor) ?? commonColor, box.style.keyword("borderLeftStyle", default: commonStyle), CGPoint(x: box.frame.minX, y: box.frame.maxY), box.frame.origin),
        ]
        for edge in edges where edge.width > 0 {
            paintEdge(edge, box: box, in: context, opacity: opacity)
        }
    }

    func paintEdge(_ edge: (name: String, width: Double, color: RGBA, style: String, from: CGPoint, to: CGPoint), box: RenderBox, in context: CGContext, opacity: Double) {
        if edge.style == "none" || edge.style == "hidden" { return }
        func stroke(_ color: RGBA, width: Double, offset: Double = 0, dash: [Double]? = nil) {
            context.saveGState()
            context.setStrokeColor(color.withAlpha(opacity).cgColor)
            context.setLineWidth(width)
            if let dash { context.setLineDash(phase: 0, lengths: dash.map { CGFloat($0) }) }
            let dx = edge.to.x - edge.from.x
            let dy = edge.to.y - edge.from.y
            let length = max(0.0001, hypot(dx, dy))
            let nx = -dy / length * offset
            let ny = dx / length * offset
            context.move(to: CGPoint(x: edge.from.x + nx, y: edge.from.y + ny))
            context.addLine(to: CGPoint(x: edge.to.x + nx, y: edge.to.y + ny))
            context.strokePath()
            context.restoreGState()
        }
        func edgeRect() -> CGRect {
            switch edge.name {
            case "Top": return CGRect(x: box.frame.minX, y: box.frame.minY, width: box.frame.width, height: edge.width)
            case "Right": return CGRect(x: box.frame.maxX - edge.width, y: box.frame.minY, width: edge.width, height: box.frame.height)
            case "Bottom": return CGRect(x: box.frame.minX, y: box.frame.maxY - edge.width, width: box.frame.width, height: edge.width)
            default: return CGRect(x: box.frame.minX, y: box.frame.minY, width: edge.width, height: box.frame.height)
            }
        }
        func fill(_ color: RGBA, rect: CGRect) {
            context.saveGState()
            context.setFillColor(color.withAlpha(opacity).cgColor)
            context.fill(rect)
            context.restoreGState()
        }
        let area = edgeRect()
        switch edge.style {
        case "solid":
            fill(edge.color, rect: area)
        case "dotted", "dashed":
            context.saveGState()
            context.clip(to: area)
            stroke(edge.color, width: edge.width, dash: edge.style == "dotted" ? [0.1, edge.width * 2] : [edge.width * 3, edge.width * 2])
            context.restoreGState()
        case "double":
            let third = edge.width / 3
            if edge.name == "Top" {
                fill(edge.color, rect: CGRect(x: area.minX, y: area.minY, width: area.width, height: third))
                fill(edge.color, rect: CGRect(x: area.minX, y: area.maxY - third, width: area.width, height: third))
            } else if edge.name == "Bottom" {
                fill(edge.color, rect: CGRect(x: area.minX, y: area.minY, width: area.width, height: third))
                fill(edge.color, rect: CGRect(x: area.minX, y: area.maxY - third, width: area.width, height: third))
            } else {
                fill(edge.color, rect: CGRect(x: area.minX, y: area.minY, width: third, height: area.height))
                fill(edge.color, rect: CGRect(x: area.maxX - third, y: area.minY, width: third, height: area.height))
            }
        case "groove", "ridge", "inset", "outset":
            let light = RGBA(red: min(1, edge.color.red + 0.55), green: min(1, edge.color.green + 0.55), blue: min(1, edge.color.blue + 0.55), alpha: edge.color.alpha)
            let dark = RGBA(red: edge.color.red * 0.45, green: edge.color.green * 0.45, blue: edge.color.blue * 0.45, alpha: edge.color.alpha)
            let firstLight = edge.style == "ridge" || edge.style == "outset"
            if edge.name == "Top" || edge.name == "Bottom" {
                fill(firstLight ? light : dark, rect: CGRect(x: area.minX, y: area.minY, width: area.width, height: edge.width / 2))
                fill(firstLight ? dark : light, rect: CGRect(x: area.minX, y: area.midY, width: area.width, height: edge.width / 2))
            } else {
                fill(firstLight ? light : dark, rect: CGRect(x: area.minX, y: area.minY, width: edge.width / 2, height: area.height))
                fill(firstLight ? dark : light, rect: CGRect(x: area.midX, y: area.minY, width: edge.width / 2, height: area.height))
            }
        default:
            fill(edge.color, rect: area)
        }
    }
}

final class ModelRenderView: UIView {
    var model: SourceModel? { didSet { setNeedsDisplay() } }
    var environment = RenderEnvironment() { didSet { setNeedsDisplay() } }
    override var contentScaleFactor: CGFloat {
        get { 3 }
        set {}
    }

    override func draw(_ rect: CGRect) {
        guard let context = UIGraphicsGetCurrentContext(), let model else {
            UIColor.white.setFill(); UIRectFill(rect); return
        }
        guard let root = LayoutEngine(model: model, environment: environment).layout() else { return }
        if let scrollY = environment.scrollY, scrollY != 0 { applyScroll(root, offset: CGPoint(x: environment.scrollX ?? 0, y: scrollY)) }
        Painter(environment: environment).paint(root, in: context)
    }

    func applyScroll(_ box: RenderBox, offset: CGPoint) {
        if box.style.keyword("overflowY", default: "visible") == "scroll" || box.style.keyword("overflowY", default: "visible") == "auto" || box.style.keyword("overflowX", default: "visible") == "scroll" || box.style.keyword("overflowX", default: "visible") == "auto" {
            box.scrollOffset = offset
        }
        for child in box.children { applyScroll(child, offset: offset) }
    }
}
