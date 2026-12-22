import CoreGraphics
import Foundation

/// Shared paint-order implementation for neutral `fillLayers` values. Native renderers
/// deliberately support the paint types Core Graphics can express directly. Unsupported
/// paint or tiling geometry is surfaced by the caller as a renderer marker rather than
/// silently approximated.
public enum DuiFillLayers {
    public static func layers(_ value: StyleValue?) -> [JSONValue] {
        guard case .fillLayers(let layers) = value else { return [] }
        return layers
    }

    public static func unsupportedReasons(_ value: StyleValue?) -> [String] {
        layers(value).flatMap { layer in
            var reasons: [String] = []
            guard case .object(let object) = layer, case .object(let paint)? = object["paint"] else {
                return ["fill layer is malformed"]
            }
            let kind = string(paint["kind"]) ?? ""
            if kind == "conicGradient" {
                reasons.append("AppKit/Core Graphics has no conic gradient primitive")
            } else if kind == "image" {
                reasons.append("fill image bytes are not available to the standalone native renderer")
            } else if kind != "solid" && kind != "linearGradient" && kind != "radialGradient" {
                reasons.append("unknown fill paint kind \(kind)")
            }
            if paint["interpolation"] != nil || paint["corner"] != nil || paint["radius"] != nil {
                reasons.append("gradient color space, corner direction or explicit radius is outside the native gradient painter")
            }
            if object["size"] != nil || object["position"] != nil || object["repeat"] != nil || object["origin"] != nil || object["clip"] != nil {
                if kind == "image" || object["size"] != nil || object["repeat"] != nil {
                    reasons.append("fill layer tiling geometry is not representable by the native box painter")
                }
            }
            return reasons
        }
    }

    public static func draw(_ value: StyleValue?, in rect: CGRect, context: CGContext) {
        for layer in layers(value) {
            guard case .object(let object) = layer, case .object(let paint)? = object["paint"] else { continue }
            switch string(paint["kind"]) {
            case "solid":
                if let color = color(paint["color"]) {
                    context.setFillColor(color)
                    context.fill(rect)
                }
            case "linearGradient":
                drawLinear(paint, in: rect, context: context)
            case "radialGradient":
                drawRadial(paint, in: rect, context: context)
            default:
                break
            }
        }
    }

    private static func drawLinear(_ paint: [String: JSONValue], in rect: CGRect, context: CGContext) {
        guard let gradient = gradient(stops: paint["stops"]) else { return }
        let angle = number(paint["angle"]) ?? 180
        let radians = angle * .pi / 180
        let dx = sin(radians)
        let dy = -cos(radians)
        let half = max(0.0001, abs(dx) * rect.width / 2 + abs(dy) * rect.height / 2)
        let center = CGPoint(x: rect.midX, y: rect.midY)
        let start = CGPoint(x: center.x - dx * half, y: center.y - dy * half)
        let end = CGPoint(x: center.x + dx * half, y: center.y + dy * half)
        context.drawLinearGradient(gradient, start: start, end: end, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }

    private static func drawRadial(_ paint: [String: JSONValue], in rect: CGRect, context: CGContext) {
        guard let gradient = gradient(stops: paint["stops"]) else { return }
        let centerPosition = position(paint["center"])
        let center = CGPoint(
            x: rect.minX + rect.width * centerPosition.x,
            y: rect.minY + rect.height * centerPosition.y
        )
        let dx = max(abs(center.x - rect.minX), abs(rect.maxX - center.x))
        let dy = max(abs(center.y - rect.minY), abs(rect.maxY - center.y))
        let radius: CGFloat
        switch string(paint["extent"]) ?? "farthestCorner" {
        case "closestSide": radius = min(abs(center.x - rect.minX), abs(rect.maxX - center.x), abs(center.y - rect.minY), abs(rect.maxY - center.y))
        case "closestCorner": radius = min(hypot(center.x - rect.minX, center.y - rect.minY), hypot(rect.maxX - center.x, center.y - rect.minY), hypot(center.x - rect.minX, rect.maxY - center.y), hypot(rect.maxX - center.x, rect.maxY - center.y))
        case "farthestSide": radius = max(abs(center.x - rect.minX), abs(rect.maxX - center.x), abs(center.y - rect.minY), abs(rect.maxY - center.y))
        default:
            radius = string(paint["shape"]) == "circle" ? max(dx, dy) * sqrt(2) : hypot(dx, dy)
        }
        context.drawRadialGradient(gradient, startCenter: center, startRadius: 0, endCenter: center, endRadius: max(0.0001, radius), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
    }

    private static func gradient(stops value: JSONValue?) -> CGGradient? {
        guard case .array(let items)? = value, !items.isEmpty else { return nil }
        var colors: [CGColor] = []
        var explicit: [CGFloat?] = []
        for item in items {
            guard case .object(let stop) = item, let color = color(stop["color"]) else { continue }
            colors.append(color)
            explicit.append(stopPosition(stop["start"]))
        }
        guard !colors.isEmpty else { return nil }
        if colors.count == 1 { colors.append(colors[0]) ; explicit.append(explicit[0]) }
        var locations = explicit
        if locations.allSatisfy({ $0 == nil }) {
            locations = locations.enumerated().map { index, _ in CGFloat(index) / CGFloat(max(1, locations.count - 1)) }
        } else {
            if locations.first == nil { locations[0] = 0 }
            if locations.last == nil { locations[locations.count - 1] = 1 }
            var index = 0
            while index < locations.count {
                if locations[index] != nil { index += 1; continue }
                var end = index
                while end < locations.count, locations[end] == nil { end += 1 }
                let before = locations[index - 1] ?? 0
                let after = locations[end] ?? 1
                for missing in index..<end {
                    locations[missing] = before + (after - before) * CGFloat(missing - index + 1) / CGFloat(end - index + 1)
                }
                index = end
            }
        }
        return CGGradient(colorsSpace: CGColorSpaceCreateDeviceRGB(), colors: colors as CFArray, locations: locations.map { $0 ?? 0 })
    }

    private static func stopPosition(_ value: JSONValue?) -> CGFloat? {
        guard case .object(let length)? = value, let amount = number(length["value"]) else { return nil }
        if string(length["unit"]) == "percent" { return CGFloat(amount / 100) }
        return nil
    }

    private static func position(_ value: JSONValue?) -> CGPoint {
        guard case .object(let object)? = value else { return CGPoint(x: 0.5, y: 0.5) }
        return CGPoint(x: axis(object["x"]), y: axis(object["y"]))
    }

    private static func axis(_ value: JSONValue?) -> CGFloat {
        guard case .object(let object)? = value, let alignment = number(object["alignment"]) else { return 0.5 }
        return CGFloat(alignment)
    }

    private static func string(_ value: JSONValue?) -> String? {
        guard case .string(let string)? = value else { return nil }
        return string
    }

    private static func number(_ value: JSONValue?) -> Double? {
        guard case .number(let number)? = value else { return nil }
        return number
    }

    private static func color(_ value: JSONValue?) -> CGColor? {
        guard case .string(let hex)? = value, let color = RGBAColor(hex: hex) else { return nil }
        return color.nsColor.cgColor
    }
}
