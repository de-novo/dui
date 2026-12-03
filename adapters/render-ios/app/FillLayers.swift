import CoreGraphics
import Foundation
import SwiftUI
import UIKit

private func fillObject(_ value: JSONValue?) -> [String: JSONValue]? {
    guard case .object(let object)? = value else { return nil }
    return object
}
private func fillArray(_ value: JSONValue?) -> [JSONValue]? {
    guard case .array(let array)? = value else { return nil }
    return array
}
private func fillString(_ value: JSONValue?) -> String? {
    guard case .string(let string)? = value else { return nil }
    return string
}
private func fillNumber(_ value: JSONValue?) -> Double? {
    guard case .number(let number)? = value else { return nil }
    return number
}
private func fillBool(_ value: JSONValue?) -> Bool {
    guard case .bool(let bool)? = value else { return false }
    return bool
}
private func fillLengthObject(_ value: JSONValue?) -> (value: Double, unit: String)? {
    guard let object = fillObject(value), let number = fillNumber(object["value"]), let unit = fillString(object["unit"]) else { return nil }
    return (number, unit)
}

func duiFillColor(_ raw: String?) -> CGColor? {
    guard let text = raw?.trimmingCharacters(in: .whitespacesAndNewlines).lowercased() else { return nil }
    if let color = RGBAColor(hex: text) {
        return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(), components: [CGFloat(color.red), CGFloat(color.green), CGFloat(color.blue), CGFloat(color.alpha)])
    }
    if text.hasPrefix("rgb") {
        let inner = text.drop(while: { $0 != "(" }).dropFirst().dropLast()
        let parts = inner.split(separator: ",").map { $0.trimmingCharacters(in: .whitespaces) }
        if parts.count >= 3 {
            func component(_ index: Int) -> CGFloat {
                let part = parts[index]
                if part.hasSuffix("%"), let value = Double(part.dropLast()) { return CGFloat(value / 100) }
                return CGFloat((Double(part) ?? 0) / 255)
            }
            let alpha = parts.count > 3 ? CGFloat(Double(parts[3]) ?? 1) : 1
            return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(), components: [component(0), component(1), component(2), alpha])
        }
    }
    let named: [String: RGBAColor] = [
        "black": RGBAColor(red: 0, green: 0, blue: 0),
        "white": RGBAColor(red: 1, green: 1, blue: 1),
        "red": RGBAColor(red: 1, green: 0, blue: 0),
        "green": RGBAColor(red: 0, green: 0.5019608, blue: 0),
        "blue": RGBAColor(red: 0, green: 0, blue: 1),
        "transparent": RGBAColor(red: 0, green: 0, blue: 0, alpha: 0),
    ]
    guard let color = named[text] else { return nil }
    return CGColor(colorSpace: CGColorSpace(name: CGColorSpace.sRGB) ?? CGColorSpaceCreateDeviceRGB(), components: [CGFloat(color.red), CGFloat(color.green), CGFloat(color.blue), CGFloat(color.alpha)])
}

struct DuiFillLayerPainter {
    let layers: [JSONValue]
    let resolver: SwiftUIStyleResolver
    let fontSize: Double
    let borderInsets: EdgeInsets
    let paddingInsets: EdgeInsets

    static func unsupportedReasons(_ layers: [JSONValue]) -> [String] {
        var reasons: [String] = []
        for layerValue in layers {
            guard let layer = fillObject(layerValue), let paint = fillObject(layer["paint"]), let kind = fillString(paint["kind"]) else {
                reasons.append("fill layer is malformed")
                continue
            }
            if kind == "conicGradient" { reasons.append("conic gradients are outside Core Graphics' native gradient primitives") }
            if kind == "image", fillObject(paint["reference"]) == nil { reasons.append("image fill layer has no image reference") }
            if fillBool(paint["repeating"]) { reasons.append("repeating fill gradients are unsupported") }
            if let repeatObject = fillObject(layer["repeat"]) {
                for axis in ["x", "y"] {
                    if let mode = fillString(repeatObject[axis]), ["space", "round"].contains(mode) {
                        reasons.append("background repeat \(mode) requires distributive tiling unsupported by the native painter")
                    }
                }
            }
        }
        return Array(Set(reasons)).sorted()
    }

    func draw(in rect: CGRect, context: CGContext) {
        for layerValue in layers {
            guard let layer = fillObject(layerValue), let paint = fillObject(layer["paint"]) else { continue }
            let origin = boxRect(rect, kind: fillString(layer["origin"]) ?? "paddingBox", includePadding: false)
            let clip = boxRect(rect, kind: fillString(layer["clip"]) ?? "borderBox", includePadding: false)
            guard origin.width > 0, origin.height > 0, clip.width > 0, clip.height > 0 else { continue }
            let image = loadImage(paint)
            let intrinsic = image.map { CGSize(width: $0.width, height: $0.height) }
            let tileSize = sizeForLayer(layer, origin: origin.size, intrinsic: intrinsic)
            guard tileSize.width > 0, tileSize.height > 0 else { continue }
            let position = positionForLayer(layer, origin: origin, tile: tileSize)
            let repeatObject = fillObject(layer["repeat"])
            let repeatX = fillString(repeatObject?["x"]) ?? "repeat"
            let repeatY = fillString(repeatObject?["y"]) ?? "repeat"
            if ["space", "round"].contains(repeatX) || ["space", "round"].contains(repeatY) { continue }
            context.saveGState()
            context.clip(to: clip)
            for x in tilePositions(position.x, tile: tileSize.width, lower: clip.minX, upper: clip.maxX, repeating: repeatX != "noRepeat") {
                for y in tilePositions(position.y, tile: tileSize.height, lower: clip.minY, upper: clip.maxY, repeating: repeatY != "noRepeat") {
                    drawPaint(paint, image: image, in: CGRect(x: x, y: y, width: tileSize.width, height: tileSize.height), context: context)
                }
            }
            context.restoreGState()
        }
    }

    private func boxRect(_ rect: CGRect, kind: String, includePadding: Bool) -> CGRect {
        var result = rect
        if kind != "borderBox" {
            result = result.insetBy(dx: (borderInsets.leading + borderInsets.trailing) / 2, dy: (borderInsets.top + borderInsets.bottom) / 2)
            result = CGRect(x: rect.minX + borderInsets.leading, y: rect.minY + borderInsets.top, width: rect.width - borderInsets.leading - borderInsets.trailing, height: rect.height - borderInsets.top - borderInsets.bottom)
        }
        if kind == "contentBox" || includePadding {
            result = CGRect(x: result.minX + paddingInsets.leading, y: result.minY + paddingInsets.top, width: max(0, result.width - paddingInsets.leading - paddingInsets.trailing), height: max(0, result.height - paddingInsets.top - paddingInsets.bottom))
        }
        return result
    }

    private func resolve(_ value: JSONValue?, horizontal: Bool, base: Double) -> Double? {
        guard let length = fillLengthObject(value) else { return nil }
        return resolver.resolveLength(Length(value: length.value, unit: length.unit), axis: horizontal ? .horizontal : .vertical, fontSize: fontSize, containerWidth: horizontal ? base : 0, containerHeight: horizontal ? 0 : base)
    }

    private func sizeForLayer(_ layer: [String: JSONValue], origin: CGSize, intrinsic: CGSize?) -> CGSize {
        guard let size = fillObject(layer["size"]), let kind = fillString(size["kind"]), kind != "auto" else {
            if let intrinsic { return intrinsic }
            return origin
        }
        if kind == "cover" || kind == "contain" {
            guard let intrinsic, intrinsic.width > 0, intrinsic.height > 0 else { return origin }
            let scale = kind == "cover" ? max(origin.width / intrinsic.width, origin.height / intrinsic.height) : min(origin.width / intrinsic.width, origin.height / intrinsic.height)
            return CGSize(width: intrinsic.width * scale, height: intrinsic.height * scale)
        }
        guard kind == "explicit" else { return intrinsic ?? origin }
        let widthValue = size["width"]
        let heightValue = size["height"]
        var width = resolve(widthValue, horizontal: true, base: origin.width)
        var height = resolve(heightValue, horizontal: false, base: origin.height)
        if width == nil, height == nil { return intrinsic ?? origin }
        if let intrinsic, intrinsic.width > 0, intrinsic.height > 0 {
            if width == nil { width = height! * intrinsic.width / intrinsic.height }
            if height == nil { height = width! * intrinsic.height / intrinsic.width }
        }
        return CGSize(width: width ?? origin.width, height: height ?? origin.height)
    }

    private func axisPosition(_ axis: JSONValue?, originStart: Double, originLength: Double, tileLength: Double, horizontal: Bool) -> Double {
        let object = fillObject(axis)
        let alignment = fillNumber(object?["alignment"]) ?? 0
        let offset = resolve(object?["offset"], horizontal: horizontal, base: originLength) ?? 0
        return originStart + (originLength - tileLength) * alignment + offset
    }

    private func positionForLayer(_ layer: [String: JSONValue], origin: CGRect, tile: CGSize) -> CGPoint {
        let position = fillObject(layer["position"])
        return CGPoint(
            x: axisPosition(position?["x"], originStart: origin.minX, originLength: origin.width, tileLength: tile.width, horizontal: true),
            y: axisPosition(position?["y"], originStart: origin.minY, originLength: origin.height, tileLength: tile.height, horizontal: false)
        )
    }

    private func tilePositions(_ start: Double, tile: Double, lower: Double, upper: Double, repeating: Bool) -> [Double] {
        guard repeating, tile > 0 else { return [start] }
        let first = Int(floor((lower - start) / tile))
        let last = Int(ceil((upper - start) / tile))
        guard last >= first else { return [] }
        return (first...last).map { start + Double($0) * tile }
    }

    private func gradientStops(_ paint: [String: JSONValue], axisLength: Double) -> (colors: [CGColor], locations: [CGFloat])? {
        guard let raw = fillArray(paint["stops"]) else { return nil }
        var colors: [CGColor] = []
        var positions: [Double?] = []
        for stopValue in raw {
            guard let stop = fillObject(stopValue), let color = duiFillColor(fillString(stop["color"])) else { continue }
            colors.append(color)
            var position: Double?
            for key in ["start", "end"] {
                if let length = fillLengthObject(stop[key]) {
                    if length.unit == "percent" { position = length.value / 100 }
                    else if length.unit == "px" { position = axisLength > 0 ? length.value / axisLength : nil }
                    if position != nil { break }
                }
            }
            positions.append(position)
        }
        guard !colors.isEmpty else { return nil }
        if positions.allSatisfy({ $0 == nil }) {
            positions = colors.indices.map { colors.count == 1 ? 0 : Double($0) / Double(colors.count - 1) }
        } else {
            positions = positions.enumerated().map { index, position in position ?? (colors.count == 1 ? 0 : Double(index) / Double(colors.count - 1)) }
        }
        let pairs = zip(positions.compactMap { $0 }, colors).sorted { $0.0 < $1.0 }
        return (pairs.map(\.1), pairs.map { CGFloat(max(0, min(1, $0.0))) })
    }

    private func drawPaint(_ paint: [String: JSONValue], image: CGImage?, in rect: CGRect, context: CGContext) {
        guard let kind = fillString(paint["kind"]) else { return }
        switch kind {
        case "solid":
            if let color = duiFillColor(fillString(paint["color"])) {
                context.setFillColor(color)
                context.fill(rect)
            }
        case "linearGradient":
            guard let stops = gradientStops(paint, axisLength: max(rect.width, rect.height)), let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: stops.colors as CFArray, locations: stops.locations) else { return }
            let angle = (fillNumber(paint["angle"]) ?? 180) * .pi / 180
            let dx = sin(angle), dy = -cos(angle)
            let center = CGPoint(x: rect.midX, y: rect.midY)
            let half = abs(rect.width * dx) / 2 + abs(rect.height * dy) / 2
            context.saveGState()
            context.clip(to: rect)
            context.drawLinearGradient(gradient, start: CGPoint(x: center.x - dx * half, y: center.y - dy * half), end: CGPoint(x: center.x + dx * half, y: center.y + dy * half), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
            context.restoreGState()
        case "radialGradient":
            guard let stops = gradientStops(paint, axisLength: max(rect.width, rect.height)), let gradient = CGGradient(colorsSpace: CGColorSpace(name: CGColorSpace.sRGB), colors: stops.colors as CFArray, locations: stops.locations) else { return }
            let centerObject = fillObject(paint["center"])
            let cx = axisPosition(centerObject?["x"], originStart: rect.minX, originLength: rect.width, tileLength: 0, horizontal: true)
            let cy = axisPosition(centerObject?["y"], originStart: rect.minY, originLength: rect.height, tileLength: 0, horizontal: false)
            let extent = fillString(paint["extent"]) ?? "farthestCorner"
            let corners = [CGPoint(x: rect.minX, y: rect.minY), CGPoint(x: rect.maxX, y: rect.minY), CGPoint(x: rect.minX, y: rect.maxY), CGPoint(x: rect.maxX, y: rect.maxY)]
            let distances = corners.map { hypot($0.x - cx, $0.y - cy) }
            let radius = extent == "closestCorner" ? distances.min() ?? 0 : distances.max() ?? 0
            guard radius > 0 else { return }
            context.saveGState()
            context.clip(to: rect)
            context.drawRadialGradient(gradient, startCenter: CGPoint(x: cx, y: cy), startRadius: 0, endCenter: CGPoint(x: cx, y: cy), endRadius: radius, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
            context.restoreGState()
        case "image":
            if let image {
                context.saveGState()
                context.translateBy(x: rect.minX, y: rect.maxY)
                context.scaleBy(x: 1, y: -1)
                context.draw(image, in: CGRect(x: 0, y: 0, width: rect.width, height: rect.height))
                context.restoreGState()
            }
        default:
            break
        }
    }

    private static var imageCache: [String: CGImage?] = [:]

    private func loadImage(_ paint: [String: JSONValue]) -> CGImage? {
        guard fillString(paint["kind"]) == "image", let reference = fillObject(paint["reference"]), let kind = fillString(reference["kind"]) else { return nil }
        var candidates: [URL] = []
        if kind == "external", let raw = fillString(reference["url"]), let url = URL(string: raw) {
            candidates.append(url)
        } else if let path = fillString(reference["path"]) {
            if let documents = FileManager.default.urls(for: .documentDirectory, in: .userDomainMask).first {
                candidates.append(documents.appendingPathComponent("fill-assets").appendingPathComponent(path))
                candidates.append(documents.appendingPathComponent("fill-assets").appendingPathComponent((path as NSString).lastPathComponent))
            }
            candidates.append(URL(fileURLWithPath: path))
        }
        for url in candidates {
            let key = url.absoluteString
            if let cached = Self.imageCache[key] { return cached }
            var data: Data?
            if url.isFileURL {
                data = try? Data(contentsOf: url)
            } else if url.scheme == "data", let comma = url.absoluteString.firstIndex(of: ",") {
                let payload = String(url.absoluteString[url.absoluteString.index(after: comma)...])
                data = Data(base64Encoded: payload)
            } else if ["http", "https"].contains(url.scheme) {
                let semaphore = DispatchSemaphore(value: 0)
                var responseData: Data?
                let configuration = URLSessionConfiguration.ephemeral
                configuration.timeoutIntervalForRequest = 10
                URLSession(configuration: configuration).dataTask(with: url) { value, _, _ in
                    responseData = value
                    semaphore.signal()
                }.resume()
                _ = semaphore.wait(timeout: .now() + 12)
                data = responseData
            }
            if let data, let image = UIImage(data: data)?.cgImage {
                Self.imageCache[key] = image
                return image
            }
            Self.imageCache[key] = nil
        }
        return nil
    }
}
