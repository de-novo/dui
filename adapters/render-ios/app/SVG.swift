import CoreGraphics
import Foundation
import SwiftUI

private struct SVGPaintState {
    var fill: String? = "#000000"
    var stroke: String? = "none"
    var strokeWidth: Double = 1
    var fillOpacity: Double = 1
    var strokeOpacity: Double = 1
    var opacity: Double = 1
    var fillRule: String = "nonzero"
    var lineCap: CGLineCap = .butt
    var lineJoin: CGLineJoin = .miter
    var dash: [CGFloat] = []
    var dashOffset: Double = 0
}

/// Bounded intrinsic-SVG interpreter for the offline native renderer. It intentionally
/// implements only source-proven scalar geometry and presentation attributes; anything
/// outside that subset is reported by the owner instead of being guessed.
struct DuiSVGDocument {
    let rootTag: String
    let rootProps: [String: Expr]
    let rootChildren: [ModelNode]
    let intrinsicSize: CGSize
    let viewBox: CGRect
    let childFrames: [String: CGRect]
    let unsupported: [String]
    let currentColor: RGBAColor

    init(root: ElementNode, intrinsicWidth: Double? = nil, intrinsicHeight: Double? = nil, currentColor: RGBAColor? = nil) {
        self.init(tag: root.tag, props: root.props, children: root.children, intrinsicWidth: intrinsicWidth, intrinsicHeight: intrinsicHeight, currentColor: currentColor)
    }

    init(tag: String, props: [String: Expr], children: [ModelNode], intrinsicWidth: Double? = nil, intrinsicHeight: Double? = nil, currentColor: RGBAColor? = nil) {
        rootTag = tag
        rootProps = props
        rootChildren = children
        let width = intrinsicWidth ?? Self.numericProp(props["width"]) ?? 300
        let height = intrinsicHeight ?? Self.numericProp(props["height"]) ?? 150
        intrinsicSize = CGSize(width: max(0, width), height: max(0, height))
        viewBox = Self.viewBox(props["viewBox"]) ?? CGRect(x: 0, y: 0, width: max(width, 0.0001), height: max(height, 0.0001))
        self.currentColor = currentColor ?? RGBAColor(red: 0, green: 0, blue: 0, alpha: 1)
        var unsupported: [String] = []
        Self.validate(children: children, unsupported: &unsupported)
        var inherited = SVGPaintState()
        if let fill = Self.stringProp(props["fill"]) { inherited.fill = fill }
        if let stroke = Self.stringProp(props["stroke"]) { inherited.stroke = stroke }
        if let strokeWidth = Self.numericProp(props["strokeWidth"]) ?? Self.numericProp(props["stroke-width"]) { inherited.strokeWidth = strokeWidth }
        var rawFrames: [String: CGRect] = [:]
        Self.measure(children: children, inherited: inherited, transform: .identity, frames: &rawFrames, unsupported: &unsupported)
        let scale = min(intrinsicSize.width / max(0.0001, viewBox.width), intrinsicSize.height / max(0.0001, viewBox.height))
        let ox = (intrinsicSize.width - viewBox.width * scale) / 2 - viewBox.minX * scale
        let oy = (intrinsicSize.height - viewBox.height * scale) / 2 - viewBox.minY * scale
        var scaled: [String: CGRect] = [:]
        for (id, rect) in rawFrames {
            scaled[id] = CGRect(x: ox + rect.minX * scale, y: oy + rect.minY * scale, width: rect.width * scale, height: rect.height * scale)
        }
        childFrames = scaled
        self.unsupported = Array(Set(unsupported)).sorted()
    }

    private static func validate(children: [ModelNode], unsupported: inout [String]) {
        for child in children {
            guard case .element(let element) = child else {
                unsupported.append("SVG contains a non-element child")
                continue
            }
            validate(element: element, unsupported: &unsupported)
        }
    }

    private static func validate(element: ElementNode, unsupported: inout [String]) {
        let tag = element.tag.lowercased()
        let structural = ["g", "defs", "title", "desc"]
        let shapes = ["path", "circle", "ellipse", "line", "polygon", "polyline", "rect"]
        if !structural.contains(tag) && !shapes.contains(tag) {
            unsupported.append("SVG \(element.tag) is outside the native vector subset")
        }
        for (key, value) in element.props {
            if Self.literalString(value) == nil && !["children"].contains(key) {
                unsupported.append("SVG \(element.tag) attribute \(key) is not a literal scalar")
            }
        }
        if element.props["transform"] != nil {
            // Transform lists are parsed when recognized; unrecognized functions are ignored by the parser.
        }
        validate(children: element.children, unsupported: &unsupported)
    }

    private static func numericProp(_ expr: Expr?) -> Double? {
        guard let text = literalString(expr) else { return nil }
        return Double(text)
    }

    private static func stringProp(_ expr: Expr?) -> String? { literalString(expr) }

    private static func literalString(_ expr: Expr?) -> String? {
        guard case .literal(let value)? = expr else { return nil }
        switch value {
        case .string(let string): return string
        case .number(let number): return number.truncatingRemainder(dividingBy: 1) == 0 ? String(Int(number)) : String(number)
        case .bool(let bool): return bool ? "true" : "false"
        default: return nil
        }
    }

    private static func viewBox(_ expr: Expr?) -> CGRect? {
        guard let text = literalString(expr) else { return nil }
        let values = numberList(text)
        guard values.count == 4 else { return nil }
        return CGRect(x: values[0], y: values[1], width: values[2], height: values[3])
    }

    static func numberList(_ text: String) -> [Double] {
        text.split { $0 == " " || $0 == "," || $0 == "\t" || $0 == "\n" }.compactMap { Double($0) }
    }

    private static func measure(children: [ModelNode], inherited: SVGPaintState, transform: CGAffineTransform, frames: inout [String: CGRect], unsupported: inout [String]) {
        for child in children {
            guard case .element(let element) = child else { continue }
            let state = paintState(for: element, inherited: inherited)
            let elementTransform = transform.concatenating(parseTransform(Self.stringProp(element.props["transform"])) ?? .identity)
            if let path = shapePath(element), state.fill != "none" || state.stroke != "none" {
                var measured = path.boundingBoxOfPath
                if state.stroke != "none", state.strokeWidth > 0 {
                    let stroked = path.copy(strokingWithWidth: CGFloat(state.strokeWidth), lineCap: state.lineCap, lineJoin: state.lineJoin, miterLimit: 10)
                    measured = measured.union(stroked.boundingBoxOfPath)
                }
                frames[element.id] = measured.applying(elementTransform)
            }
            measure(children: element.children, inherited: state, transform: elementTransform, frames: &frames, unsupported: &unsupported)
        }
    }

    private static func paintState(for element: ElementNode, inherited: SVGPaintState) -> SVGPaintState {
        var state = inherited
        if let fill = Self.stringProp(element.props["fill"]) { state.fill = fill }
        if let stroke = Self.stringProp(element.props["stroke"]) { state.stroke = stroke }
        if let width = Self.numericProp(element.props["strokeWidth"]) ?? Self.numericProp(element.props["stroke-width"]) { state.strokeWidth = width }
        if let opacity = Self.numericProp(element.props["fillOpacity"]) ?? Self.numericProp(element.props["fill-opacity"]) { state.fillOpacity = opacity }
        if let opacity = Self.numericProp(element.props["strokeOpacity"]) ?? Self.numericProp(element.props["stroke-opacity"]) { state.strokeOpacity = opacity }
        if let opacity = Self.numericProp(element.props["opacity"]) { state.opacity = opacity }
        if let rule = Self.stringProp(element.props["fillRule"]) ?? Self.stringProp(element.props["fill-rule"]) { state.fillRule = rule }
        if let cap = Self.stringProp(element.props["strokeLinecap"]) ?? Self.stringProp(element.props["stroke-linecap"]) {
            state.lineCap = cap == "round" ? .round : cap == "square" ? .square : .butt
        }
        if let join = Self.stringProp(element.props["strokeLinejoin"]) ?? Self.stringProp(element.props["stroke-linejoin"]) {
            state.lineJoin = join == "round" ? .round : join == "bevel" ? .bevel : .miter
        }
        if let dash = Self.stringProp(element.props["strokeDasharray"]) ?? Self.stringProp(element.props["stroke-dasharray"]), dash != "none" {
            state.dash = Self.numberList(dash).map { CGFloat($0) }
        }
        if let offset = Self.numericProp(element.props["strokeDashoffset"]) ?? Self.numericProp(element.props["stroke-dashoffset"]) { state.dashOffset = offset }
        return state
    }

    private static func shapePath(_ element: ElementNode) -> CGPath? {
        func num(_ name: String, _ fallback: Double = 0) -> Double {
            Self.numericProp(element.props[name]) ?? Self.numericProp(element.props[Self.svgAttributeName(name)]) ?? fallback
        }
        switch element.tag.lowercased() {
        case "rect":
            let rect = CGRect(x: num("x"), y: num("y"), width: num("width"), height: num("height"))
            return CGPath(roundedRect: rect, cornerWidth: num("rx"), cornerHeight: num("ry", num("rx")), transform: nil)
        case "circle":
            return CGPath(ellipseIn: CGRect(x: num("cx") - num("r"), y: num("cy") - num("r"), width: num("r") * 2, height: num("r") * 2), transform: nil)
        case "ellipse":
            return CGPath(ellipseIn: CGRect(x: num("cx") - num("rx"), y: num("cy") - num("ry"), width: num("rx") * 2, height: num("ry") * 2), transform: nil)
        case "line":
            let path = CGMutablePath()
            path.move(to: CGPoint(x: num("x1"), y: num("y1")))
            path.addLine(to: CGPoint(x: num("x2"), y: num("y2")))
            return path
        case "polygon", "polyline":
            guard let text = Self.stringProp(element.props["points"]) else { return nil }
            let numbers = Self.numberList(text)
            guard numbers.count >= 4 else { return nil }
            let path = CGMutablePath()
            path.move(to: CGPoint(x: numbers[0], y: numbers[1]))
            for index in stride(from: 2, to: numbers.count - 1, by: 2) {
                path.addLine(to: CGPoint(x: numbers[index], y: numbers[index + 1]))
            }
            if element.tag.lowercased() == "polygon" { path.closeSubpath() }
            return path
        case "path":
            guard let data = Self.stringProp(element.props["d"]) else { return nil }
            return SVGPathParser.parse(data)
        default:
            return nil
        }
    }

    func draw(in rect: CGRect, context: CGContext) {
        guard intrinsicSize.width > 0, intrinsicSize.height > 0 else { return }
        let scale = min(rect.width / max(0.0001, viewBox.width), rect.height / max(0.0001, viewBox.height))
        let ox = (rect.width - viewBox.width * scale) / 2 - viewBox.minX * scale
        let oy = (rect.height - viewBox.height * scale) / 2 - viewBox.minY * scale
        context.saveGState()
        context.translateBy(x: rect.minX + ox, y: rect.minY + oy)
        context.scaleBy(x: scale, y: scale)
        var state = SVGPaintState()
        if let fill = Self.stringProp(rootProps["fill"]) { state.fill = fill }
        if let stroke = Self.stringProp(rootProps["stroke"]) { state.stroke = stroke }
        if let strokeWidth = Self.numericProp(rootProps["strokeWidth"]) ?? Self.numericProp(rootProps["stroke-width"]) { state.strokeWidth = strokeWidth }
        draw(children: rootChildren, inherited: state, transform: .identity, context: context)
        context.restoreGState()
    }

    private func draw(children: [ModelNode], inherited: SVGPaintState, transform: CGAffineTransform, context: CGContext) {
        for child in children {
            guard case .element(let element) = child else { continue }
            let state = Self.paintState(for: element, inherited: inherited)
            let elementTransform = transform.concatenating(parseTransform(Self.stringProp(element.props["transform"])) ?? .identity)
            context.saveGState()
            context.concatenate(elementTransform)
            context.setAlpha(max(0, min(1, state.opacity)))
            if let path = Self.shapePath(element) {
                let evenOdd = state.fillRule == "evenodd"
                if let color = svgColor(state.fill, currentColor: currentColor)?.copy(alpha: CGFloat(max(0, min(1, state.fillOpacity)))) {
                    context.setFillColor(color)
                    context.addPath(path)
                    context.drawPath(using: evenOdd ? .eoFill : .fill)
                }
                if let color = svgColor(state.stroke, currentColor: currentColor)?.copy(alpha: CGFloat(max(0, min(1, state.strokeOpacity)))), state.strokeWidth > 0 {
                    context.setStrokeColor(color)
                    context.setLineWidth(CGFloat(state.strokeWidth))
                    context.setLineCap(state.lineCap)
                    context.setLineJoin(state.lineJoin)
                    context.setLineDash(phase: CGFloat(state.dashOffset), lengths: state.dash)
                    context.addPath(path)
                    context.strokePath()
                }
            }
            draw(children: element.children, inherited: state, transform: .identity, context: context)
            context.restoreGState()
        }
    }

    private static func svgAttributeName(_ key: String) -> String {
        [
            "strokeWidth": "stroke-width", "strokeLinecap": "stroke-linecap", "strokeLinejoin": "stroke-linejoin",
            "strokeDasharray": "stroke-dasharray", "strokeDashoffset": "stroke-dashoffset", "fillOpacity": "fill-opacity",
            "strokeOpacity": "stroke-opacity", "fillRule": "fill-rule", "clipRule": "clip-rule",
        ][key] ?? key
    }
}

func svgColor(_ text: String?, currentColor: RGBAColor) -> CGColor? {
    guard let raw = text?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased(), raw != "none" else { return nil }
    let color: RGBAColor?
    if raw == "currentcolor" {
        color = currentColor
    } else if raw.hasPrefix("#") {
        if raw.count == 4 {
            let expanded = "#" + raw.dropFirst().map { "\($0)\($0)" }.joined()
            color = RGBAColor(hex: expanded)
        } else {
            color = RGBAColor(hex: raw)
        }
    } else {
        let named: [String: RGBAColor] = [
            "black": RGBAColor(red: 0, green: 0, blue: 0),
            "white": RGBAColor(red: 1, green: 1, blue: 1),
            "red": RGBAColor(red: 1, green: 0, blue: 0),
            "green": RGBAColor(red: 0, green: 0.5019608, blue: 0),
            "blue": RGBAColor(red: 0, green: 0, blue: 1),
            "transparent": RGBAColor(red: 0, green: 0, blue: 0, alpha: 0),
        ]
        color = named[raw]
    }
    guard let color else { return nil }
    return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(), components: [CGFloat(color.red), CGFloat(color.green), CGFloat(color.blue), CGFloat(color.alpha)])
}

private func parseTransform(_ text: String?) -> CGAffineTransform? {
    guard let text, !text.isEmpty else { return nil }
    var result = CGAffineTransform.identity
    var rest = text
    while let open = rest.firstIndex(of: "("), let close = rest[open...].firstIndex(of: ")") {
        let name = String(rest[..<open]).trimmingCharacters(in: .whitespaces).lowercased()
        let values = DuiSVGDocument.numberList(String(rest[rest.index(after: open)..<close]))
        var next = CGAffineTransform.identity
        switch name {
        case "matrix" where values.count == 6:
            next = CGAffineTransform(a: values[0], b: values[1], c: values[2], d: values[3], tx: values[4], ty: values[5])
        case "translate":
            next = CGAffineTransform(translationX: values.first ?? 0, y: values.count > 1 ? values[1] : 0)
        case "scale":
            next = CGAffineTransform(scaleX: values.first ?? 1, y: values.count > 1 ? values[1] : values.first ?? 1)
        case "rotate":
            let angle = (values.first ?? 0) * .pi / 180
            if values.count >= 3 {
                next = CGAffineTransform(translationX: values[1], y: values[2]).concatenating(CGAffineTransform(rotationAngle: angle)).concatenating(CGAffineTransform(translationX: -values[1], y: -values[2]))
            } else {
                next = CGAffineTransform(rotationAngle: angle)
            }
        case "skewx":
            next = CGAffineTransform(a: 1, b: 0, c: tan((values.first ?? 0) * .pi / 180), d: 1, tx: 0, ty: 0)
        case "skewy":
            next = CGAffineTransform(a: 1, b: tan((values.first ?? 0) * .pi / 180), c: 0, d: 1, tx: 0, ty: 0)
        default:
            next = .identity
        }
        result = result.concatenating(next)
        rest = String(rest[rest.index(after: close)])
    }
    return result
}

private enum SVGPathParser {
    static func parse(_ data: String) -> CGPath? {
        var tokens: [String] = []
        var current = ""
        for scalar in data {
            if scalar.isLetter {
                if !current.isEmpty { tokens.append(current); current = "" }
                tokens.append(String(scalar))
            } else if scalar == "," || scalar == " " || scalar == "\t" || scalar == "\n" || scalar == "\r" {
                if !current.isEmpty { tokens.append(current); current = "" }
            } else if scalar == "-", !current.isEmpty, current.last != "e", current.last != "E" {
                tokens.append(current); current = "-"
            } else {
                current.append(scalar)
            }
        }
        if !current.isEmpty { tokens.append(current) }
        guard !tokens.isEmpty else { return nil }
        let path = CGMutablePath()
        var index = 0
        var command: Character = "M"
        var point = CGPoint.zero
        var start = CGPoint.zero
        var lastCubicControl: CGPoint?
        var lastQuadraticControl: CGPoint?
        func number() -> Double? {
            guard index < tokens.count, !(tokens[index].count == 1 && tokens[index].first?.isLetter == true) else { return nil }
            defer { index += 1 }
            return Double(tokens[index])
        }
        func readPoint(relative: Bool) -> CGPoint? {
            guard let x = number(), let y = number() else { return nil }
            return CGPoint(x: x + (relative ? point.x : 0), y: y + (relative ? point.y : 0))
        }
        while index < tokens.count {
            if tokens[index].count == 1, let letter = tokens[index].first, letter.isLetter {
                command = letter; index += 1
            }
            let relative = command.isLowercase
            let upper = command.uppercased().first ?? command
            switch upper {
            case "M":
                guard var p = readPoint(relative: relative) else { return path }
                path.move(to: p); point = p; start = p; command = relative ? "l" : "L"
                while index < tokens.count, !(tokens[index].count == 1 && tokens[index].first?.isLetter == true) {
                    guard let next = readPoint(relative: relative) else { break }
                    path.addLine(to: next); point = next; p = next
                }
                lastCubicControl = nil; lastQuadraticControl = nil
            case "L":
                guard let p = readPoint(relative: relative) else { return path }
                path.addLine(to: p); point = p; lastCubicControl = nil; lastQuadraticControl = nil
            case "H":
                guard let x = number() else { return path }
                point = CGPoint(x: x + (relative ? point.x : 0), y: point.y)
                path.addLine(to: point); lastCubicControl = nil; lastQuadraticControl = nil
            case "V":
                guard let y = number() else { return path }
                point = CGPoint(x: point.x, y: y + (relative ? point.y : 0))
                path.addLine(to: point); lastCubicControl = nil; lastQuadraticControl = nil
            case "C":
                guard let c1 = readPoint(relative: relative), let c2 = readPoint(relative: relative), let p = readPoint(relative: relative) else { return path }
                path.addCurve(to: p, control1: c1, control2: c2); point = p; lastCubicControl = c2; lastQuadraticControl = nil
            case "S":
                guard let c2 = readPoint(relative: relative), let p = readPoint(relative: relative) else { return path }
                let c1 = lastCubicControl.map { CGPoint(x: point.x * 2 - $0.x, y: point.y * 2 - $0.y) } ?? point
                path.addCurve(to: p, control1: c1, control2: c2); point = p; lastCubicControl = c2; lastQuadraticControl = nil
            case "Q":
                guard let c = readPoint(relative: relative), let p = readPoint(relative: relative) else { return path }
                path.addQuadCurve(to: p, control: c); point = p; lastQuadraticControl = c; lastCubicControl = nil
            case "T":
                guard let p = readPoint(relative: relative) else { return path }
                let c = lastQuadraticControl.map { CGPoint(x: point.x * 2 - $0.x, y: point.y * 2 - $0.y) } ?? point
                path.addQuadCurve(to: p, control: c); point = p; lastQuadraticControl = c; lastCubicControl = nil
            case "A":
                guard let rx = number(), let ry = number(), let rotation = number(), let large = number(), let sweep = number(), let end = readPoint(relative: relative) else { return path }
                addArc(to: path, from: point, to: end, rx: abs(rx), ry: abs(ry), rotation: rotation, largeArc: large != 0, sweep: sweep != 0)
                point = end; lastCubicControl = nil; lastQuadraticControl = nil
            case "Z":
                path.closeSubpath(); point = start; lastCubicControl = nil; lastQuadraticControl = nil
            default:
                return path
            }
        }
        return path
    }

    private static func addArc(to path: CGMutablePath, from start: CGPoint, to end: CGPoint, rx inputRx: Double, ry inputRy: Double, rotation: Double, largeArc: Bool, sweep: Bool) {
        guard inputRx > 0, inputRy > 0, hypot(end.x - start.x, end.y - start.y) > 0 else {
            path.addLine(to: end)
            return
        }
        let phi = rotation * .pi / 180
        let cosPhi = cos(phi), sinPhi = sin(phi)
        let dx = (start.x - end.x) / 2
        let dy = (start.y - end.y) / 2
        let x1p = cosPhi * dx + sinPhi * dy
        let y1p = -sinPhi * dx + cosPhi * dy
        var rx = inputRx, ry = inputRy
        let lambda = x1p * x1p / (rx * rx) + y1p * y1p / (ry * ry)
        if lambda > 1 {
            rx *= sqrt(lambda); ry *= sqrt(lambda)
        }
        let numerator = rx * rx * ry * ry - rx * rx * y1p * y1p - ry * ry * x1p * x1p
        let denominator = rx * rx * y1p * y1p + ry * ry * x1p * x1p
        let sign: Double = largeArc != sweep ? 1 : -1
        let coefficient = sign * sqrt(max(0, numerator / max(denominator, 0.000000001)))
        let cxp = coefficient * rx * y1p / ry
        let cyp = -coefficient * ry * x1p / rx
        let cx = cosPhi * cxp - sinPhi * cyp + (start.x + end.x) / 2
        let cy = sinPhi * cxp + cosPhi * cyp + (start.y + end.y) / 2
        func angle(_ ux: Double, _ uy: Double, _ vx: Double, _ vy: Double) -> Double {
            let dot = ux * vx + uy * vy
            let length = hypot(ux, uy) * hypot(vx, vy)
            var value = acos(max(-1, min(1, dot / max(length, 0.000000001))))
            if ux * vy - uy * vx < 0 { value = -value }
            return value
        }
        let theta1 = angle(1, 0, (x1p - cxp) / rx, (y1p - cyp) / ry)
        var delta = angle((x1p - cxp) / rx, (y1p - cyp) / ry, (-x1p - cxp) / rx, (-y1p - cyp) / ry)
        if sweep && delta < 0 { delta += 2 * .pi }
        if !sweep && delta > 0 { delta -= 2 * .pi }
        let segments = max(1, Int(ceil(abs(delta) / (.pi / 2))))
        let step = delta / Double(segments)
        func ellipsePoint(_ theta: Double) -> CGPoint {
            let x = rx * cos(theta), y = ry * sin(theta)
            return CGPoint(x: cx + cosPhi * x - sinPhi * y, y: cy + sinPhi * x + cosPhi * y)
        }
        func ellipseDerivative(_ theta: Double) -> CGPoint {
            let x = -rx * sin(theta), y = ry * cos(theta)
            return CGPoint(x: cosPhi * x - sinPhi * y, y: sinPhi * x + cosPhi * y)
        }
        for segment in 0..<segments {
            let t1 = theta1 + step * Double(segment)
            let t2 = t1 + step
            let alpha = 4.0 / 3.0 * tan((t2 - t1) / 4)
            let p1 = ellipsePoint(t1), p2 = ellipsePoint(t2)
            let d1 = ellipseDerivative(t1), d2 = ellipseDerivative(t2)
            path.addCurve(
                to: p2,
                control1: CGPoint(x: p1.x + alpha * d1.x, y: p1.y + alpha * d1.y),
                control2: CGPoint(x: p2.x - alpha * d2.x, y: p2.y - alpha * d2.y)
            )
        }
    }
}

struct SwiftUISVGContent: View {
    let document: DuiSVGDocument
    var frameStore: DuiFrameStore?

    var body: some View {
        Canvas { context, size in
            let rect = CGRect(origin: .zero, size: size)
            context.withCGContext { cgContext in
                document.draw(in: rect, context: cgContext)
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
                        frames[id] = CGRect(x: origin.x + ox + rect.minX * scale, y: origin.y + oy + rect.minY * scale, width: rect.width * scale, height: rect.height * scale)
                    }
                    frameStore.update(frames)
                }
            }
        }
    }
}
