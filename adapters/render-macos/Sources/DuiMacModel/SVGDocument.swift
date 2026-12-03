import CoreGraphics
import Foundation

/// Serializable, measurable subset of an intrinsic SVG subtree. Rendering itself is delegated
/// to AppKit's image support; the geometry table is renderer evidence for exported node ids.
public struct DuiSVGDocument {
    public var xml: String
    public var intrinsicSize: CGSize
    public var childFrames: [String: CGRect]
    public var unsupported: [String]

    public init(root: ElementNode) {
        self.init(tag: root.tag, props: root.props, children: root.children)
    }

    public init(tag: String, props: [String: Expr], children: [ModelNode], intrinsicWidth: Double? = nil, intrinsicHeight: Double? = nil) {
        var unsupported: [String] = []
        let width = intrinsicWidth ?? Self.numericProp(props["width"]) ?? 300
        let height = intrinsicHeight ?? Self.numericProp(props["height"]) ?? 150
        intrinsicSize = CGSize(width: max(0, width), height: max(0, height))
        xml = Self.serializeElement(tag: tag, props: props, children: children, isRoot: true, unsupported: &unsupported)

        var frames: [String: CGRect] = [:]
        let viewBox = Self.viewBox(props["viewBox"]) ?? CGRect(x: 0, y: 0, width: width, height: height)
        let scale = min(width / max(0.0001, viewBox.width), height / max(0.0001, viewBox.height))
        let tx = (width - viewBox.width * scale) / 2 - viewBox.minX * scale
        let ty = (height - viewBox.height * scale) / 2 - viewBox.minY * scale
        var inherited = SVGPaintState()
        inherited.fill = Self.stringProp(props["fill"])
        inherited.stroke = Self.stringProp(props["stroke"])
        inherited.strokeWidth = Self.numericProp(props["strokeWidth"]) ?? Self.numericProp(props["stroke-width"])
        Self.measureChildren(children, inherited: inherited, transform: (scale, tx, ty), frames: &frames, unsupported: &unsupported)
        childFrames = frames
        self.unsupported = unsupported
    }

    private struct SVGPaintState {
        var fill: String?
        var stroke: String?
        var strokeWidth: Double?
    }

    private static func serializeElement(tag: String, props: [String: Expr], children: [ModelNode], isRoot: Bool = false, unsupported: inout [String]) -> String {
        var output = "<\(tag)"
        if isRoot { output += " xmlns=\"http://www.w3.org/2000/svg\"" }
        for key in props.keys.sorted() {
            guard key != "children", let value = literalString(props[key]) else { continue }
            output += " \(svgAttributeName(key))=\"\(escape(value))\""
        }
        if children.isEmpty { return output + "/>" }
        output += ">"
        for child in children {
            switch child {
            case .element(let childElement): output += serializeElement(tag: childElement.tag, props: childElement.props, children: childElement.children, unsupported: &unsupported)
            case .text(let text): output += escape(text.parts.compactMap { literalString($0) }.joined())
            default: unsupported.append("SVG \(tag) contains a non-SVG \(child.id) node")
            }
        }
        return output + "</\(tag)>"
    }

    private static func serializeElement(_ element: ElementNode, isRoot: Bool = false, unsupported: inout [String]) -> String {
        serializeElement(tag: element.tag, props: element.props, children: element.children, isRoot: isRoot, unsupported: &unsupported)
    }

    private static func measureChildren(_ children: [ModelNode], inherited: SVGPaintState, transform: (scale: Double, tx: Double, ty: Double), frames: inout [String: CGRect], unsupported: inout [String]) {
        for child in children {
            guard case .element(let element) = child else { continue }
            var state = inherited
            if let fill = stringProp(element.props["fill"]) { state.fill = fill }
            if let stroke = stringProp(element.props["stroke"]) { state.stroke = stroke }
            if let width = numericProp(element.props["strokeWidth"]) ?? numericProp(element.props["stroke-width"]) { state.strokeWidth = width }
            if element.props["transform"] != nil { unsupported.append("SVG transform on \(element.tag) is not measured") }
            if let local = localBounds(element, state: state) {
                frames[element.id] = CGRect(
                    x: local.minX * transform.scale + transform.tx,
                    y: local.minY * transform.scale + transform.ty,
                    width: local.width * transform.scale,
                    height: local.height * transform.scale
                )
            } else if !["g", "defs", "title", "desc"].contains(element.tag.lowercased()) {
                unsupported.append("SVG \(element.tag) geometry is unsupported")
            }
            measureChildren(element.children, inherited: state, transform: transform, frames: &frames, unsupported: &unsupported)
        }
    }

    private static func localBounds(_ element: ElementNode, state: SVGPaintState) -> CGRect? {
        let strokeInset = 0.0
        func expand(_ rect: CGRect) -> CGRect { rect.insetBy(dx: -strokeInset, dy: -strokeInset) }
        func num(_ name: String, _ fallback: Double = 0) -> Double {
            numericProp(element.props[name]) ?? numericProp(element.props[svgAttributeName(name)]) ?? fallback
        }
        switch element.tag.lowercased() {
        case "rect": return expand(CGRect(x: num("x"), y: num("y"), width: num("width"), height: num("height")))
        case "circle": return expand(CGRect(x: num("cx") - num("r"), y: num("cy") - num("r"), width: num("r") * 2, height: num("r") * 2))
        case "ellipse": return expand(CGRect(x: num("cx") - num("rx"), y: num("cy") - num("ry"), width: num("rx") * 2, height: num("ry") * 2))
        case "line":
            let x1 = num("x1"), y1 = num("y1"), x2 = num("x2"), y2 = num("y2")
            return expand(CGRect(x: min(x1, x2), y: min(y1, y2), width: abs(x2 - x1), height: abs(y2 - y1)))
        case "polyline", "polygon":
            guard let points = stringProp(element.props["points"]) else { return nil }
            let numbers = numberList(points)
            var xs: [Double] = [], ys: [Double] = []
            for index in stride(from: 0, to: numbers.count - 1, by: 2) { xs.append(numbers[index]); ys.append(numbers[index + 1]) }
            guard let minX = xs.min(), let maxX = xs.max(), let minY = ys.min(), let maxY = ys.max() else { return nil }
            return expand(CGRect(x: minX, y: minY, width: maxX - minX, height: maxY - minY))
        case "path":
            guard let data = stringProp(element.props["d"]) else { return nil }
            return expand(pathControlBounds(data))
        default: return nil
        }
    }

    /// Bounds of the path control polygon. For straight-line paths this is exact; curve
    /// extrema may be slightly conservative, which is preferable to inventing unproven shape geometry.
    private static func pathControlBounds(_ data: String) -> CGRect {
        var tokens: [String] = []
        var current = ""
        for scalar in data {
            if scalar.isLetter {
                if !current.isEmpty { tokens.append(current); current = "" }
                tokens.append(String(scalar))
            } else if scalar == "," || scalar == " " || scalar == "\t" || scalar == "\n" {
                if !current.isEmpty { tokens.append(current); current = "" }
            } else if scalar == "-", !current.isEmpty, current.last != "e", current.last != "E" {
                tokens.append(current); current = "-"
            } else {
                current.append(scalar)
            }
        }
        if !current.isEmpty { tokens.append(current) }
        var index = 0
        var command: Character = "M"
        var point = CGPoint.zero
        var start = CGPoint.zero
        var xs: [Double] = []
        var ys: [Double] = []
        func number() -> Double? {
            while index < tokens.count, tokens[index].count == 1, tokens[index].first?.isLetter == true { return nil }
            guard index < tokens.count else { return nil }
            defer { index += 1 }
            return Double(tokens[index])
        }
        func readPoint(relative: Bool) -> CGPoint? {
            guard let x = number(), let y = number() else { return nil }
            return CGPoint(x: x + (relative ? point.x : 0), y: y + (relative ? point.y : 0))
        }
        func include(_ p: CGPoint) { xs.append(p.x); ys.append(p.y) }
        while index < tokens.count {
            if tokens[index].count == 1, let letter = tokens[index].first, letter.isLetter {
                command = letter; index += 1
            }
            let relative = command.isLowercase
            switch Character(command.uppercased()) {
            case "M":
                guard let p = readPoint(relative: relative) else { return measured(xs, ys) }
                point = p; start = p; include(p); command = relative ? "l" : "L"
            case "L", "T":
                guard let p = readPoint(relative: relative) else { return measured(xs, ys) }
                point = p; include(p)
            case "H":
                guard let x = number() else { return measured(xs, ys) }
                point = CGPoint(x: x + (relative ? point.x : 0), y: point.y); include(point)
            case "V":
                guard let y = number() else { return measured(xs, ys) }
                point = CGPoint(x: point.x, y: y + (relative ? point.y : 0)); include(point)
            case "C":
                guard let c1 = readPoint(relative: relative), let c2 = readPoint(relative: relative), let p = readPoint(relative: relative) else { return measured(xs, ys) }
                include(c1); include(c2); include(p); point = p
            case "S", "Q":
                guard let c = readPoint(relative: relative), let p = readPoint(relative: relative) else { return measured(xs, ys) }
                include(c); include(p); point = p
            case "A":
                // Endpoint arcs are bounded by endpoint plus radii. This deliberately remains
                // conservative because sweep direction determines the exact ellipse segment.
                guard let rx = number(), let ry = number(), number() != nil, number() != nil, number() != nil, let p = readPoint(relative: relative) else { return measured(xs, ys) }
                include(CGPoint(x: min(point.x, p.x) - rx, y: min(point.y, p.y) - ry))
                include(CGPoint(x: max(point.x, p.x) + rx, y: max(point.y, p.y) + ry))
                point = p
            case "Z": point = start
            default: return measured(xs, ys)
            }
        }
        return measured(xs, ys)
    }

    private static func measured(_ xs: [Double], _ ys: [Double]) -> CGRect {
        guard let minX = xs.min(), let maxX = xs.max(), let minY = ys.min(), let maxY = ys.max() else { return .zero }
        return CGRect(x: minX, y: minY, width: maxX - minX, height: maxY - minY)
    }

    private static func numberList(_ text: String) -> [Double] {
        text.split { $0 == " " || $0 == "," || $0 == "\t" || $0 == "\n" }.compactMap { Double($0) }
    }

    private static func viewBox(_ expr: Expr?) -> CGRect? {
        guard let text = literalString(expr) else { return nil }
        let values = numberList(text)
        guard values.count == 4 else { return nil }
        return CGRect(x: values[0], y: values[1], width: values[2], height: values[3])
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

    private static func svgAttributeName(_ key: String) -> String {
        [
            "viewBox": "viewBox", "fillOpacity": "fill-opacity", "fillRule": "fill-rule",
            "strokeWidth": "stroke-width", "strokeLinecap": "stroke-linecap", "strokeLinejoin": "stroke-linejoin",
            "strokeDasharray": "stroke-dasharray", "strokeDashoffset": "stroke-dashoffset", "strokeMiterlimit": "stroke-miterlimit",
            "clipRule": "clip-rule", "stopColor": "stop-color", "stopOpacity": "stop-opacity", "vectorEffect": "vector-effect",
        ][key] ?? key
    }

    private static func escape(_ value: String) -> String {
        value.replacingOccurrences(of: "&", with: "&amp;")
            .replacingOccurrences(of: "\"", with: "&quot;")
            .replacingOccurrences(of: "<", with: "&lt;")
            .replacingOccurrences(of: ">", with: "&gt;")
    }
}
