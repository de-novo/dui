import AppKit
import Foundation
import UniformTypeIdentifiers

struct RGBA { var r, g, b, a: UInt8 }

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let renders = (try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any])["renders"] as! [[String: Any]]
let region = document["region"] as! [String: Any]
let regionRect = CGRect(x: number(region["x"]!), y: number(region["y"]!), width: number(region["width"]!), height: number(region["height"]!))
let plateRect = document["plate"] as! [String: Any]
let plateCrop = CGRect(x: number(plateRect["x"]!), y: number(plateRect["y"]!), width: number(plateRect["width"]!), height: number(plateRect["height"]!))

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
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }

func loadPNG(_ url: URL) throws -> Bitmap {
    let data = try Data(contentsOf: url)
    guard let src = CGImageSourceCreateWithData(data as CFData, nil),
          let image = CGImageSourceCreateImageAtIndex(src, 0, nil),
          let space = CGColorSpace(name: CGColorSpace.sRGB) else { throw CocoaError(.fileReadCorruptFile) }
    let width = image.width, height = image.height
    var pixels = [RGBA](repeating: RGBA(r: 0, g: 0, b: 0, a: 0), count: width * height)
    let context = CGContext(data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4, space: space, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Bitmap(width: width, height: height, pixels: pixels)
}

func hex(_ text: String) -> RGBA {
    var value: UInt64 = 0
    Scanner(string: String(text.dropFirst())).scanHexInt64(&value)
    return RGBA(r: UInt8((value >> 16) & 0xff), g: UInt8((value >> 8) & 0xff), b: UInt8(value & 0xff), a: 255)
}

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}

func nonblank(_ image: Bitmap) -> Int {
    image.pixels.reduce(0) { $0 + (($1.r < 250 || $1.g < 250 || $1.b < 250) ? 1 : 0) }
}

struct DiffCount { var any = 0, over20 = 0, maxDelta = 0, area = 0 }

func compare(_ a: Bitmap, _ b: Bitmap, bounds: CGRect?) -> DiffCount {
    let width = min(a.width, b.width), height = min(a.height, b.height)
    var limit = CGRect(x: 0, y: 0, width: width, height: height)
    if let bounds { limit = limit.intersection(bounds) }
    var count = DiffCount()
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    count.area = max(0, x1 - x0) * max(0, y1 - y0)
    if a.width != b.width || a.height != b.height { count.maxDelta = 255; count.any = count.area; count.over20 = count.area; return count }
    for y in y0..<y1 {
        for x in x0..<x1 {
            let d = delta(a.pixels[a.index(x, y)], b.pixels[b.index(x, y)])
            if d > 0 { count.any += 1 }
            if d > 20 { count.over20 += 1 }
            if d > count.maxDelta { count.maxDelta = d }
        }
    }
    return count
}

func pack(_ count: DiffCount) -> [String: Any] {
    ["pixels": count.area, "deltaOver0": count.any, "deltaOver20": count.over20, "maxDelta": count.maxDelta]
}

func inkBounds(_ image: Bitmap) -> [String: Any] {
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1, n = 0
    for y in 0..<image.height {
        for x in 0..<image.width where image.pixels[image.index(x, y)].r < 250 || image.pixels[image.index(x, y)].g < 250 || image.pixels[image.index(x, y)].b < 250 {
            n += 1
            minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
        }
    }
    if n == 0 { return ["count": 0, "rect": NSNull()] }
    return ["count": n, "rect": ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]]
}

func colorBounds(_ image: Bitmap, color: RGBA) -> [String: Any] {
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1, n = 0
    for y in 0..<image.height {
        for x in 0..<image.width where delta(image.pixels[image.index(x, y)], color) == 0 {
            n += 1
            minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
        }
    }
    if n == 0 { return ["count": 0, "rect": NSNull()] }
    return ["count": n, "rect": ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]]
}

func sample(_ image: Bitmap, _ x: Int, _ y: Int) -> [Int] {
    guard let pixel = image.at(x, y) else { return [] }
    return [Int(pixel.r), Int(pixel.g), Int(pixel.b)]
}

func alignedDelta(_ reference: Bitmap, _ candidate: Bitmap) -> [String: Any] {
    func origin(_ image: Bitmap) -> (Int, Int, Int, Int)? {
        var minX = image.width, minY = image.height, maxX = -1, maxY = -1
        for y in 0..<image.height {
            for x in 0..<image.width where image.pixels[image.index(x, y)].r < 250 || image.pixels[image.index(x, y)].g < 250 || image.pixels[image.index(x, y)].b < 250 {
                minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
            }
        }
        if maxX < 0 { return nil }
        return (minX, minY, maxX, maxY)
    }
    guard let left = origin(reference), let right = origin(candidate) else { return ["status": "no-ink"] }
    let dx = right.0 - left.0, dy = right.1 - left.1
    var any = 0, over = 0, maxD = 0, area = 0
    for y in left.1...left.3 {
        for x in left.0...left.2 {
            let xx = x + dx, yy = y + dy
            guard let pixel = candidate.at(xx, yy) else { continue }
            area += 1
            let d = delta(reference.pixels[reference.index(x, y)], pixel)
            if d > 0 { any += 1 }
            if d > 20 { over += 1 }
            if d > maxD { maxD = d }
        }
    }
    return ["shift": ["x": dx, "y": dy], "area": area, "deltaOver0": any, "deltaOver20": over, "maxDelta": maxD, "note": "Diagnostic after aligning ink origins. Not a correction of the replay."]
}

func renderRecord(_ meaning: String, _ id: String, _ width: Int, _ pass: String) -> [String: Any]? {
    renders.first { ($0["meaning"] as? String) == meaning && ($0["id"] as? String) == id && Int(number($0["width"]!)) == width && ($0["pass"] as? String) == pass }
}

var rows: [[String: Any]] = []
var plates: [(String, Int, String, Bitmap, Bitmap)] = []

for item in document["cases"] as! [[String: Any]] {
    let meaning = item["meaning"] as! String
    let id = item["id"] as! String
    let expect = dict(item["expect"])
    let oracle = expect["pixels"] as? String ?? "reported"
    for viewport in document["viewports"] as! [[String: Any]] {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(meaning)-\(id)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("appkit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("appkit-\(stem)-b.png"))
        let repeatReference = compare(referenceA, referenceB, bounds: nil)
        let repeatCandidate = compare(candidateA, candidateB, bounds: nil)
        let against = compare(referenceA, candidateA, bounds: nil)
        let regionAgainst = compare(referenceA, candidateA, bounds: regionRect)
        var samples: [[String: Any]] = []
        for entry in list(expect["samples"]) + list(expect["referenceSamples"]) {
            let sampleEntry = dict(entry)
            let x = Int(number(sampleEntry["x"]!)), y = Int(number(sampleEntry["y"]!))
            let color = hex(sampleEntry["color"] as! String)
            let left = referenceA.at(x, y)
            let right = candidateA.at(x, y)
            samples.append([
                "at": [x, y],
                "expected": [Int(color.r), Int(color.g), Int(color.b)],
                "swiftui": sample(referenceA, x, y),
                "appkit": sample(candidateA, x, y),
                "swiftuiMatch": left.map { delta($0, color) == 0 } ?? false,
                "appkitMatch": right.map { delta($0, color) == 0 } ?? false,
            ])
        }
        var inks: [[String: Any]] = []
        for entry in list(expect["inks"]) {
            let ink = dict(entry)
            let color = hex(ink["color"] as! String)
            inks.append(["color": ink["color"] as! String, "expected": ink["rect"] as Any, "swiftui": colorBounds(referenceA, color: color), "appkit": colorBounds(candidateA, color: color)])
        }
        let record = renderRecord(meaning, id, width, "a")
        let appkit = dict(record?["appkit"])
        let swiftui = dict(record?["swiftui"])
        let verdict: String
        switch oracle {
        case "geometry":
            verdict = against.over20 <= repeatReference.over20 && candidateA.width == referenceA.width ? "measured-match" : "measured-mismatch"
        case "coordinate-negative":
            verdict = against.over20 > repeatReference.over20 ? "coordinate-control-disagreed" : "coordinate-control-failed"
        case "text":
            verdict = "measured-text"
        case "symbolic":
            verdict = "symbolic"
        case "unsupported":
            verdict = "unsupported"
        default:
            verdict = "measured-reported"
        }
        var row: [String: Any] = [
            "meaning": meaning,
            "id": id,
            "oracle": oracle,
            "verdict": verdict,
            "width": width,
            "height": height,
            "pixelSize": ["swiftui": [referenceA.width, referenceA.height], "appkit": [candidateA.width, candidateA.height]],
            "nonblank": ["swiftuiA": nonblank(referenceA), "swiftuiB": nonblank(referenceB), "appkitA": nonblank(candidateA), "appkitB": nonblank(candidateB)],
            "referenceRepeat": pack(repeatReference),
            "appkitRepeat": pack(repeatCandidate),
            "appkitAgainstSwiftUI": ["whole": pack(against), "region360x300": pack(regionAgainst)],
            "candidateExceedsReferenceRepeat": against.over20 > repeatReference.over20,
            "inkBounds": ["swiftui": inkBounds(referenceA), "appkit": inkBounds(candidateA)],
            "samples": samples,
            "colorBounds": inks,
            "swiftuiBackend": swiftui["backend"] as Any,
            "appkitBackend": appkit["backend"] as Any,
            "appkitEvidence": appkit,
        ]
        if oracle == "text" { row["alignedGlyphDiagnostic"] = alignedDelta(referenceA, candidateA) }
        rows.append(row)
        plates.append(("\(meaning) \(id)", width, stem, referenceA, candidateA))
    }
}

let scaleItem = dict(document["scaleControl"])
let scaleViewport = dict(scaleItem["viewport"])
let scaleWidth = Int(number(scaleViewport["width"]!))
let scaleStem = "layout.overlay-scale2-\(scaleWidth)"
let scaleA = try loadPNG(source.appendingPathComponent("swiftui-\(scaleStem)-a.png"))
let scaleB = try loadPNG(source.appendingPathComponent("swiftui-\(scaleStem)-b.png"))
let scaleAppA = try loadPNG(source.appendingPathComponent("appkit-\(scaleStem)-a.png"))
let scaleAppB = try loadPNG(source.appendingPathComponent("appkit-\(scaleStem)-b.png"))
let scaleExpect = dict(scaleItem["expect"])
let scalePixel = dict(scaleExpect["pixel"])
let scaleMatch = scaleA.width == Int(number(scalePixel["width"]!)) && scaleA.height == Int(number(scalePixel["height"]!)) && scaleAppA.width == scaleA.width && scaleAppA.height == scaleA.height
let scaleAgainst = compare(scaleA, scaleAppA, bounds: nil)
rows.append([
    "meaning": "layout.overlay",
    "id": "scale2",
    "oracle": "scale",
    "verdict": scaleMatch && scaleAgainst.over20 == 0 && compare(scaleA, scaleB, bounds: nil).over20 == 0 && compare(scaleAppA, scaleAppB, bounds: nil).over20 == 0 ? "scale-match" : "scale-mismatch",
    "width": scaleWidth,
    "pixelSize": ["swiftui": [scaleA.width, scaleA.height], "appkit": [scaleAppA.width, scaleAppA.height]],
    "expectedPixel": [Int(number(scalePixel["width"]!)), Int(number(scalePixel["height"]!))],
    "referenceRepeat": pack(compare(scaleA, scaleB, bounds: nil)),
    "appkitRepeat": pack(compare(scaleAppA, scaleAppB, bounds: nil)),
    "appkitAgainstSwiftUI": ["whole": pack(scaleAgainst)],
    "note": "Scale 2 is a separate bitmap size. It is not compared to the scale-1 buffer.",
])

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 { for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) } }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

let groups = Dictionary(grouping: plates, by: { "\($0.0.split(separator: " ").first ?? "")-\($0.1)" })
for (key, group) in groups {
    let ordered = group.sorted { $0.2 < $1.2 }
    let cellW = Int(plateCrop.width), cellH = Int(plateCrop.height), label = 16, columns = 3
    let plateW = columns * cellW
    let plateH = ordered.count * (cellH + label)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in ordered.enumerated() {
        let top = rowIndex * (cellH + label) + label
        let images = [crop(row.3, plateCrop), crop(row.4, plateCrop)]
        for (column, image) in images.enumerated() {
            for y in 0..<image.height { for x in 0..<image.width { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) } }
        }
        let left = images[0], right = images[1]
        for y in 0..<min(left.height, right.height) {
            for x in 0..<min(left.width, right.width) {
                let d = delta(left.pixels[left.index(x, y)], right.pixels[right.index(x, y)])
                let pixel = d > 20 ? RGBA(r: 196, g: 32, b: 42, a: 255) : d > 0 ? RGBA(r: 176, g: 176, b: 255, a: 255) : RGBA(r: 255, g: 255, b: 255, a: 255)
                put(2 * cellW + x, top + y, pixel)
            }
        }
    }
    let context = CGContext(data: &pixels, width: plateW, height: plateH, bitsPerComponent: 8, bytesPerRow: plateW * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(plateH))
    context.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    let attributes: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.black]
    for (rowIndex, row) in ordered.enumerated() {
        let y = CGFloat(rowIndex * (cellH + label))
        for (column, title) in ["\(row.2) SwiftUI", "AppKit", "delta"].enumerated() {
            (title as NSString).draw(in: CGRect(x: column * cellW + 4, y: Int(y), width: cellW - 8, height: label), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-\(key).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

let results: [String: Any] = [
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": document["mismatch"] as Any,
        "measured-match": "geometry oracle and delta>20 does not exceed the SwiftUI repeat",
        "symbolic": "state was read from the control or binding; pixels are not the oracle",
        "unsupported": "the named expression does not accept this input",
        "measured-text": "pixels and an origin-aligned diagnostic; not an acceptance oracle",
        "measured-reported": "pixels were captured and the declared loss predicts they need not match",
        "coordinate-control-disagreed": "the unflipped control differs from the top-left reference",
    ],
    "columns": document["columns"] as Any,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
let counts = Dictionary(grouping: rows, by: { $0["verdict"] as! String }).mapValues(\.count)
print(counts.map { "\($0.key)=\($0.value)" }.sorted().joined(separator: " "))
