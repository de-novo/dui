import AppKit
import Foundation
import UniformTypeIdentifiers

struct RGBA {
    var r, g, b, a: UInt8
}

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let rendersDocument = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any]
let region = document["region"] as! [String: Any]
let regionRect = CGRect(x: number(region["x"]!), y: number(region["y"]!), width: number(region["width"]!), height: number(region["height"]!))
let viewports = document["viewports"] as! [[String: Any]]
let cases = document["cases"] as! [[String: Any]]
var semanticIndex: [String: [String: Any]] = [:]
for record in rendersDocument["renders"] as! [[String: Any]] {
    let key = "\(record["id"] as! String)-\(Int(number(record["width"]!)))-\(record["pass"] as! String)"
    semanticIndex[key] = record
}

struct Bitmap {
    var width, height: Int
    var pixels: [RGBA]
    func index(_ x: Int, _ y: Int) -> Int { y * width + x }
    func at(_ x: Int, _ y: Int) -> RGBA? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        return pixels[index(x, y)]
    }
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }

func loadPNG(_ url: URL) throws -> Bitmap {
    let data = try Data(contentsOf: url)
    guard let src = CGImageSourceCreateWithData(data as CFData, nil),
          let image = CGImageSourceCreateImageAtIndex(src, 0, nil),
          let space = CGColorSpace(name: CGColorSpace.sRGB) else { throw CocoaError(.fileReadCorruptFile) }
    let width = image.width
    let height = image.height
    var pixels = [RGBA](repeating: RGBA(r: 0, g: 0, b: 0, a: 0), count: width * height)
    let context = CGContext(
        data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Bitmap(width: width, height: height, pixels: pixels)
}

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}

func nonblank(_ image: Bitmap) -> Int {
    image.pixels.reduce(0) { $0 + (($1.r < 250 || $1.g < 250 || $1.b < 250) ? 1 : 0) }
}

struct DiffCount {
    var any = 0
    var over20 = 0
    var maxDelta = 0
    var area = 0
}

func compare(_ a: Bitmap, _ b: Bitmap, bounds: CGRect?) -> DiffCount {
    let width = min(a.width, b.width)
    let height = min(a.height, b.height)
    var limit = CGRect(x: 0, y: 0, width: width, height: height)
    if let bounds { limit = limit.intersection(bounds) }
    var count = DiffCount()
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    count.area = max(0, x1 - x0) * max(0, y1 - y0)
    for y in y0..<y1 {
        for x in x0..<x1 {
            let difference = delta(a.pixels[a.index(x, y)], b.pixels[b.index(x, y)])
            if difference > 0 { count.any += 1 }
            if difference > 20 { count.over20 += 1 }
            if difference > count.maxDelta { count.maxDelta = difference }
        }
    }
    return count
}

func dict(_ count: DiffCount) -> [String: Any] {
    [
        "pixels": count.area,
        "deltaOver0": count.any,
        "deltaOver20": count.over20,
        "maxDelta": count.maxDelta,
        "ratioOver20": count.area == 0 ? 1 : Double(count.over20) / Double(count.area),
    ]
}

func near(_ pixel: RGBA, _ rgb: [Int], _ tolerance: Int) -> Bool {
    delta(pixel, RGBA(r: UInt8(rgb[0]), g: UInt8(rgb[1]), b: UInt8(rgb[2]), a: 255)) <= tolerance
}

func inkMinX(_ image: Bitmap) -> Int {
    var minX = image.width
    for y in 0..<image.height {
        for x in 0..<image.width {
            let pixel = image.pixels[image.index(x, y)]
            if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 { minX = min(minX, x); break }
        }
    }
    return minX == image.width ? -1 : minX
}

func colorCount(_ image: Bitmap, _ rgb: [Int]) -> Int {
    var count = 0
    let target = RGBA(r: UInt8(rgb[0]), g: UInt8(rgb[1]), b: UInt8(rgb[2]), a: 255)
    for pixel in image.pixels where delta(pixel, target) <= 72 && min(pixel.r, pixel.g, pixel.b) < 200 {
        count += 1
    }
    return count
}

func bands(_ image: Bitmap, _ rect: CGRect) -> Int {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var runs = 0
    var inside = false
    var gap = 0
    for y in y0..<y1 {
        var ink = false
        if x0 < x1 {
            for x in x0..<x1 {
                let pixel = image.pixels[image.index(x, y)]
                if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 { ink = true; break }
            }
        }
        if ink {
            if !inside { runs += 1; inside = true }
            gap = 0
        } else if inside {
            gap += 1
            if gap >= 2 { inside = false }
        }
    }
    return runs
}

func hexRGB(_ text: String) -> [Int] {
    var value: UInt64 = 0
    Scanner(string: String(text.dropFirst())).scanHexInt64(&value)
    return [Int((value >> 16) & 255), Int((value >> 8) & 255), Int(value & 255)]
}

func matches(_ actual: Any?, _ expected: Any) -> Bool {
    if let expected = expected as? [String] { return (actual as? [String]) == expected }
    if let expected = expected as? String { return (actual as? String) == expected }
    if let expected = expected as? Bool {
        if let actual = actual as? Bool { return actual == expected }
        if let actual = actual as? NSNumber { return actual.boolValue == expected }
        return false
    }
    if let expected = expected as? NSNumber, let actual = actual as? NSNumber { return actual.isEqual(to: expected) }
    return false
}

func semanticValue(_ record: [String: Any], _ arm: String, _ field: String) -> Any? {
    let armRecord = record[arm] as? [String: Any]
    let semantic = armRecord?["semantic"] as? [String: Any]
    return semantic?[field]
}

struct PlateRow {
    var label: String
    var meaning: String
    var width: Int
    var reference: Bitmap
    var candidate: Bitmap
}

var rows: [[String: Any]] = []
var plateRows: [PlateRow] = []
var failedChecks = 0

for item in cases {
    let checks = item["checks"] as! [[String: Any]]
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(item["id"] as! String)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("uikit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("uikit-\(stem)-b.png"))
        for image in [referenceA, referenceB, candidateA, candidateB] where image.width != width || image.height != height {
            throw CocoaError(.fileReadCorruptFile)
        }
        let referenceRepeatWhole = compare(referenceA, referenceB, bounds: nil)
        let referenceRepeatRegion = compare(referenceA, referenceB, bounds: regionRect)
        let candidateWhole = compare(referenceA, candidateA, bounds: nil)
        let candidateRegion = compare(referenceA, candidateA, bounds: regionRect)
        let candidateRepeatWhole = compare(candidateA, candidateB, bounds: nil)
        let record = semanticIndex["\(stem)-a"]
        var checkRows: [[String: Any]] = []
        for check in checks {
            let type = check["type"] as! String
            func armCheck(_ arm: String) -> [String: Any] {
                guard let arms = check["arms"] as? [String: Any], let one = arms[arm] as? [String: Any] else { return check }
                var merged = check
                for (key, value) in one { merged[key] = value }
                return merged
            }
            func judge(_ image: Bitmap, _ arm: String) -> [String: Any] {
                let spec = armCheck(arm)
                switch type {
                case "sample":
                    let x = Int(number(spec["x"]!)), y = Int(number(spec["y"]!))
                    let rgb = (spec["rgb"] as! [Any]).map { Int(number($0)) }
                    let tolerance = Int(number(spec["tolerance"]!))
                    let pixel = image.at(x, y)
                    let pass = pixel != nil && near(pixel!, rgb, tolerance)
                    return ["pass": pass, "expected": rgb, "actual": pixel.map { [Int($0.r), Int($0.g), Int($0.b)] } ?? []]
                case "ink-min-x":
                    let value = inkMinX(image)
                    let pass = (spec["min"].map { value >= Int(number($0)) } ?? true) && (spec["max"].map { value <= Int(number($0)) } ?? true)
                    return ["pass": pass, "actual": value]
                case "ink-color":
                    let count = colorCount(image, hexRGB(spec["hex"] as! String))
                    return ["pass": count >= Int(number(spec["min"]!)), "actual": count]
                case "bands":
                    let rect = CGRect(x: number(spec["x"]!), y: number(spec["y"]!), width: number(spec["width"]!), height: number(spec["height"]!))
                    let count = bands(image, rect)
                    let pass = count >= Int(number(spec["min"]!)) && count <= Int(number(spec["max"]!))
                    return ["pass": pass, "actual": count]
                case "nonblank-min":
                    let count = nonblank(image)
                    return ["pass": count >= Int(number(spec["min"]!)), "actual": count]
                case "semantic":
                    let actual = record.flatMap { semanticValue($0, arm, spec["field"] as! String) }
                    let expected = spec["equals"]!
                    let pass = matches(actual, expected)
                    return ["pass": pass, "expected": expected, "actual": actual ?? NSNull()]
                default:
                    return ["pass": false, "actual": "unknown-check"]
                }
            }
            let swift = judge(referenceA, "swiftui")
            let kit = judge(candidateA, "uikit")
            if (swift["pass"] as! Bool) == false { failedChecks += 1 }
            if (kit["pass"] as! Bool) == false { failedChecks += 1 }
            var row: [String: Any] = ["type": type, "swiftui": swift, "uikit": kit]
            if let field = check["field"] { row["field"] = field }
            if let equals = check["equals"] { row["equals"] = equals }
            if let arms = check["arms"] { row["arms"] = arms }
            checkRows.append(row)
        }
        rows.append([
            "id": item["id"] as! String,
            "meaning": item["meaning"] as! String,
            "twin": item["twin"] as! String,
            "assertion": item["assertion"] as! String,
            "width": width,
            "height": height,
            "nonblank": [
                "swiftuiA": nonblank(referenceA),
                "swiftuiB": nonblank(referenceB),
                "uikitA": nonblank(candidateA),
                "uikitB": nonblank(candidateB),
            ],
            "referenceRepeat": ["whole": dict(referenceRepeatWhole), "region": dict(referenceRepeatRegion)],
            "uikitRepeat": ["whole": dict(candidateRepeatWhole)],
            "uikitAgainstSwiftUI": ["whole": dict(candidateWhole), "region": dict(candidateRegion)],
            "candidateExceedsReferenceRepeat": candidateWhole.over20 > referenceRepeatWhole.over20,
            "checks": checkRows,
        ])
        plateRows.append(PlateRow(label: item["id"] as! String, meaning: item["meaning"] as! String, width: width, reference: referenceA, candidate: candidateA))
    }
}

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 {
        for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) }
    }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

let show = CGRect(x: 0, y: 0, width: 240, height: 180)
let labelHeight = 18
let columns = 3
let cellW = Int(show.width)
let cellH = Int(show.height)
let groups = Dictionary(grouping: plateRows, by: { "\($0.meaning)-\($0.width)" })
for (key, group) in groups {
    let ordered = group.sorted { lhs, rhs in
        let left = cases.firstIndex { ($0["id"] as! String) == lhs.label } ?? 0
        let right = cases.firstIndex { ($0["id"] as! String) == rhs.label } ?? 0
        return left < right
    }
    let plateW = columns * cellW
    let plateH = ordered.count * (cellH + labelHeight)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in ordered.enumerated() {
        let top = rowIndex * (cellH + labelHeight) + labelHeight
        let images = [crop(row.reference, show), crop(row.candidate, show)]
        for (column, image) in images.enumerated() {
            for y in 0..<image.height {
                for x in 0..<image.width { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) }
            }
        }
        let left = images[0]
        let right = images[1]
        for y in 0..<min(left.height, right.height) {
            for x in 0..<min(left.width, right.width) {
                let difference = delta(left.pixels[left.index(x, y)], right.pixels[right.index(x, y)])
                let pixel = difference > 20 ? RGBA(r: 196, g: 32, b: 42, a: 255) : difference > 0 ? RGBA(r: 176, g: 176, b: 255, a: 255) : RGBA(r: 255, g: 255, b: 255, a: 255)
                put(2 * cellW + x, top + y, pixel)
            }
        }
    }
    let context = CGContext(
        data: &pixels, width: plateW, height: plateH, bitsPerComponent: 8, bytesPerRow: plateW * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(plateH))
    context.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    let font = NSFont.systemFont(ofSize: 11)
    let style = NSMutableParagraphStyle()
    style.lineBreakMode = .byTruncatingTail
    let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black, .paragraphStyle: style]
    for (rowIndex, row) in ordered.enumerated() {
        let y = CGFloat(rowIndex * (cellH + labelHeight))
        let titles = ["\(row.label) SwiftUI", "UIKit replay", "delta > 20 red, 1...20 blue"]
        for (column, title) in titles.enumerated() {
            (title as NSString).draw(in: CGRect(x: CGFloat(column * cellW + 4), y: y, width: CGFloat(cellW - 8), height: CGFloat(labelHeight)), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-\(key).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else {
        throw CocoaError(.fileWriteUnknown)
    }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

let results: [String: Any] = [
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": document["mismatch"] as! String,
        "nonblank": document["nonblank"] as! String,
        "region": region,
        "plate": "top-left 240×180, red means channel delta > 20, blue means delta 1 through 20",
        "candidateExceedsReferenceRepeat": "whole-frame delta>20 count against SwiftUI pass a is greater than SwiftUI pass a against pass b",
        "checks": "each frozen assertion is scored on SwiftUI pass a and UIKit pass a",
    ],
    "failedChecks": failedChecks,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys])
    .write(to: output.appendingPathComponent("results.json"))
let exceeded = rows.filter { ($0["candidateExceedsReferenceRepeat"] as! Bool) }.count
print("rows \(rows.count) failed-checks \(failedChecks) exceeding-repeat \(exceeded)")
