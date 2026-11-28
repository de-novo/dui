import AppKit
import Foundation
import UniformTypeIdentifiers

struct RGBA { var r, g, b, a: UInt8 }

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let renders = (try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any])["renders"] as! [[String: Any]]
let region = document["region"] as! [String: Any]
let regionRect = CGRect(x: number(region["x"]!), y: number(region["y"]!), width: number(region["width"]!), height: number(region["height"]!))
let plateRect = document["plate"] as! [String: Any]
let plateCrop = CGRect(x: number(plateRect["x"]!), y: number(plateRect["y"]!), width: number(plateRect["width"]!), height: number(plateRect["height"]!))
let viewports = document["viewports"] as! [[String: Any]]
let cases = document["cases"] as! [[String: Any]]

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
func text(_ value: Any?) -> String { value as! String }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }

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
    let width = min(a.width, b.width)
    let height = min(a.height, b.height)
    var limit = CGRect(x: 0, y: 0, width: width, height: height)
    if let bounds { limit = limit.intersection(bounds) }
    var count = DiffCount()
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    count.area = max(0, x1 - x0) * max(0, y1 - y0)
    if a.width != b.width || a.height != b.height {
        count.maxDelta = 255
        count.any = count.area
        count.over20 = count.area
        return count
    }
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

func pack(_ count: DiffCount) -> [String: Any] {
    [
        "pixels": count.area,
        "deltaOver0": count.any,
        "deltaOver20": count.over20,
        "maxDelta": count.maxDelta,
    ]
}

func inkBounds(_ image: Bitmap) -> [String: Any] {
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1, count = 0
    for y in 0..<image.height {
        for x in 0..<image.width {
            let pixel = image.pixels[image.index(x, y)]
            if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 {
                count += 1
                minX = min(minX, x)
                minY = min(minY, y)
                maxX = max(maxX, x)
                maxY = max(maxY, y)
            }
        }
    }
    if count == 0 { return ["count": 0, "rect": NSNull()] }
    return ["count": count, "rect": ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]]
}

func colorStats(_ image: Bitmap, _ colorText: String) -> [String: Any] {
    let target = hex(colorText)
    var count = 0
    var sumX = 0
    var sumY = 0
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1
    for y in 0..<image.height {
        for x in 0..<image.width {
            let pixel = image.pixels[image.index(x, y)]
            if delta(pixel, target) <= 48 && min(pixel.r, pixel.g, pixel.b) < 210 {
                count += 1
                sumX += x
                sumY += y
                minX = min(minX, x)
                minY = min(minY, y)
                maxX = max(maxX, x)
                maxY = max(maxY, y)
            }
        }
    }
    if count == 0 { return ["color": colorText, "count": 0, "rect": NSNull()] }
    return [
        "color": colorText,
        "count": count,
        "centroid": ["x": Double(sumX) / Double(count), "y": Double(sumY) / Double(count)],
        "rect": ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1],
    ]
}

func bands(_ image: Bitmap) -> Int {
    var runs = 0
    var inside = false
    var gap = 0
    for y in 0..<image.height {
        var ink = false
        for x in 0..<image.width {
            let pixel = image.pixels[image.index(x, y)]
            if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 { ink = true; break }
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

func alignedDelta(_ reference: Bitmap, _ candidate: Bitmap) -> [String: Any] {
    func origin(_ image: Bitmap) -> (Int, Int, Int, Int)? {
        var minX = image.width, minY = image.height, maxX = -1, maxY = -1
        for y in 0..<image.height {
            for x in 0..<image.width {
                let pixel = image.pixels[image.index(x, y)]
                if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 {
                    minX = min(minX, x)
                    minY = min(minY, y)
                    maxX = max(maxX, x)
                    maxY = max(maxY, y)
                }
            }
        }
        if maxX < 0 { return nil }
        return (minX, minY, maxX, maxY)
    }
    guard let left = origin(reference), let right = origin(candidate) else { return ["status": "no-ink"] }
    let dx = right.0 - left.0
    let dy = right.1 - left.1
    var any = 0, over = 0, maxD = 0, area = 0
    for y in left.1...left.3 {
        for x in left.0...left.2 {
            guard let pixel = candidate.at(x + dx, y + dy) else { continue }
            area += 1
            let difference = delta(reference.pixels[reference.index(x, y)], pixel)
            if difference > 0 { any += 1 }
            if difference > 20 { over += 1 }
            if difference > maxD { maxD = difference }
        }
    }
    return [
        "shift": ["x": dx, "y": dy],
        "area": area,
        "deltaOver0": any,
        "deltaOver20": over,
        "maxDelta": maxD,
        "appliedToImages": false,
        "note": "Diagnostic after aligning ink origins. The captured PNGs were not moved.",
    ]
}

func renderRecord(_ id: String, _ width: Int, _ pass: String) -> [String: Any]? {
    renders.first { ($0["id"] as? String) == id && Int(number($0["width"]!)) == width && ($0["pass"] as? String) == pass }
}

func rectDelta(_ left: [String: Any], _ right: [String: Any]) -> [String: Any] {
    guard let a = left["rect"] as? [String: Any], let b = right["rect"] as? [String: Any] else { return ["status": "missing"] }
    return [
        "x": Int(number(b["x"]!)) - Int(number(a["x"]!)),
        "y": Int(number(b["y"]!)) - Int(number(a["y"]!)),
        "width": Int(number(b["width"]!)) - Int(number(a["width"]!)),
        "height": Int(number(b["height"]!)) - Int(number(a["height"]!)),
    ]
}

func firstBaseline(_ record: [String: Any]?, _ arm: String) -> Any {
    let semantic = dict(record?[arm])
    let core = dict(arm == "uikit" ? semantic["coreText"] : semantic["coreTextPrediction"])
    let lines = list(core["lines"])
    guard let line = lines.first as? [String: Any] else { return NSNull() }
    let origin = dict(semantic["origin"])
    let frame = dict(semantic["frame"])
    let top = arm == "uikit" ? number(frame["y"]!) : number(origin["y"]!)
    return [
        "baselineFromControlTop": number(line["baselineFromTop"]!),
        "baselineInViewport": top + number(line["baselineFromTop"]!),
        "ascent": number(line["ascent"]!),
        "descent": number(line["descent"]!),
        "lineCount": lines.count,
        "source": arm == "uikit" ? "UILabel attributed string via Core Text" : "Core Text prediction of the source string, not the SwiftUI bitmap",
    ]
}

var rows: [[String: Any]] = []
var plates: [(String, Int, Bitmap, Bitmap)] = []
var empty = 0

for item in cases {
    let id = item["id"] as! String
    let colors = Array(Set(list(dict(dict(item["sourceDeclaration"])["values"])["runs"]).map { text(dict($0)["color"]) })).sorted()
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(id)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("uikit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("uikit-\(stem)-b.png"))
        let expectedScale = 1
        for image in [referenceA, referenceB, candidateA, candidateB] where image.width != width * expectedScale || image.height != height * expectedScale {
            throw CocoaError(.fileReadCorruptFile)
        }
        let referenceRepeat = compare(referenceA, referenceB, bounds: nil)
        let candidateRepeat = compare(candidateA, candidateB, bounds: nil)
        let against = compare(referenceA, candidateA, bounds: nil)
        let regionAgainst = compare(referenceA, candidateA, bounds: regionRect)
        let referenceInk = inkBounds(referenceA)
        let candidateInk = inkBounds(candidateA)
        if (referenceInk["count"] as! Int) == 0 || (candidateInk["count"] as! Int) == 0 { empty += 1 }
        let record = renderRecord(id, width, "a")
        var row: [String: Any] = [
            "id": id,
            "role": item["role"] as! String,
            "width": width,
            "height": height,
            "pixelSize": ["swiftui": [referenceA.width, referenceA.height], "uikit": [candidateA.width, candidateA.height]],
            "nonblank": [
                "swiftuiA": nonblank(referenceA),
                "swiftuiB": nonblank(referenceB),
                "uikitA": nonblank(candidateA),
                "uikitB": nonblank(candidateB),
            ],
            "referenceRepeat": pack(referenceRepeat),
            "candidateRepeat": pack(candidateRepeat),
            "candidateAgainstReference": ["whole": pack(against), "region360x300": pack(regionAgainst)],
            "candidateExceedsReferenceRepeat": against.over20 > referenceRepeat.over20,
            "inkBounds": ["swiftui": referenceInk, "uikit": candidateInk],
            "inkBoundsDelta": rectDelta(referenceInk, candidateInk),
            "lineBands": ["swiftui": bands(referenceA), "uikit": bands(candidateA)],
            "colors": [
                "swiftui": colors.map { colorStats(referenceA, $0) },
                "uikit": colors.map { colorStats(candidateA, $0) },
            ],
            "baseline": [
                "swiftuiPrediction": firstBaseline(record, "swiftui"),
                "uikit": firstBaseline(record, "uikit"),
            ],
            "alignedGlyphDiagnostic": alignedDelta(referenceA, candidateA),
            "imagesShifted": false,
            "swiftui": dict(record?["swiftui"]),
            "uikit": dict(record?["uikit"]),
            "trace": item["trace"] as Any,
        ]
        if let planOnly = item["planOnly"] as? [String: Any] {
            let sibling = planOnly["sibling"] as! String
            let reversed = planOnly["reversedSibling"] as! String
            let siblingReference = try loadPNG(source.appendingPathComponent("swiftui-\(sibling)-\(width)-a.png"))
            let reversedCandidate = try loadPNG(source.appendingPathComponent("uikit-\(reversed)-\(width)-a.png"))
            let siblingCandidate = try loadPNG(source.appendingPathComponent("uikit-\(sibling)-\(width)-a.png"))
            let referenceHeld = compare(referenceA, siblingReference, bounds: nil)
            let candidateFollowsReversed = compare(candidateA, reversedCandidate, bounds: nil)
            let candidateLeavesSibling = compare(candidateA, siblingCandidate, bounds: nil)
            row["planOnly"] = [
                "field": planOnly["field"] as! String,
                "mutation": planOnly["mutation"] as! String,
                "referenceMatchesUnmutatedSibling": pack(referenceHeld),
                "referenceIsolated": referenceHeld.over20 == 0 && referenceHeld.any == 0,
                "candidateMatchesReversedSibling": pack(candidateFollowsReversed),
                "candidateDiffersFromUnmutatedSibling": candidateLeavesSibling.over20 > 0,
            ]
        }
        rows.append(row)
        plates.append((id, width, referenceA, candidateA))
    }
}

let scaleItem = dict(document["scaleControl"])
let scaleViewport = dict(scaleItem["viewport"])
let scaleWidth = Int(number(scaleViewport["width"]!))
let scaleHeight = Int(number(scaleViewport["height"]!))
let scale = Int(number(scaleItem["scale"]!))
let scaleStem = "scale2-\(scaleWidth)"
let scaleReferenceA = try loadPNG(source.appendingPathComponent("swiftui-\(scaleStem)-a.png"))
let scaleReferenceB = try loadPNG(source.appendingPathComponent("swiftui-\(scaleStem)-b.png"))
let scaleCandidateA = try loadPNG(source.appendingPathComponent("uikit-\(scaleStem)-a.png"))
let scaleCandidateB = try loadPNG(source.appendingPathComponent("uikit-\(scaleStem)-b.png"))
let expectedPixel = dict(dict(scaleItem["expect"])["pixel"])
let scaleSizeMatches = scaleReferenceA.width == Int(number(expectedPixel["width"]!))
    && scaleReferenceA.height == Int(number(expectedPixel["height"]!))
    && scaleCandidateA.width == scaleReferenceA.width
    && scaleCandidateA.height == scaleReferenceA.height
let scaleRepeatReference = compare(scaleReferenceA, scaleReferenceB, bounds: nil)
let scaleRepeatCandidate = compare(scaleCandidateA, scaleCandidateB, bounds: nil)
rows.append([
    "id": "scale2",
    "role": "scale",
    "width": scaleWidth,
    "height": scaleHeight,
    "scale": scale,
    "pixelSize": ["swiftui": [scaleReferenceA.width, scaleReferenceA.height], "uikit": [scaleCandidateA.width, scaleCandidateA.height]],
    "expectedPixel": [Int(number(expectedPixel["width"]!)), Int(number(expectedPixel["height"]!))],
    "scaleSizeMatches": scaleSizeMatches,
    "referenceRepeat": pack(scaleRepeatReference),
    "candidateRepeat": pack(scaleRepeatCandidate),
    "candidateAgainstReference": ["whole": pack(compare(scaleReferenceA, scaleCandidateA, bounds: nil))],
    "note": "Scale 2 is a separate bitmap size. It is not compared to the scale-1 buffer.",
    "imagesShifted": false,
])

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX))
    let y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX))
    let y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 {
        for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) }
    }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

let groups = Dictionary(grouping: plates, by: { $0.1 })
for (width, group) in groups {
    let ordered = group.sorted { lhs, rhs in
        let left = cases.firstIndex { ($0["id"] as! String) == lhs.0 } ?? 0
        let right = cases.firstIndex { ($0["id"] as! String) == rhs.0 } ?? 0
        return left < right
    }
    let cellW = Int(plateCrop.width)
    let cellH = Int(plateCrop.height)
    let labelHeight = 18
    let columns = 3
    let plateW = columns * cellW
    let plateH = ordered.count * (cellH + labelHeight)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in ordered.enumerated() {
        let top = rowIndex * (cellH + labelHeight) + labelHeight
        let images = [crop(row.2, plateCrop), crop(row.3, plateCrop)]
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
                let pixel = difference > 20
                    ? RGBA(r: 196, g: 32, b: 42, a: 255)
                    : difference > 0 ? RGBA(r: 176, g: 176, b: 255, a: 255) : RGBA(r: 255, g: 255, b: 255, a: 255)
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
        let titles = ["\(row.0) SwiftUI Text.+", "UILabel attributedText", "raw delta, images not shifted"]
        for (column, title) in titles.enumerated() {
            (title as NSString).draw(
                in: CGRect(x: CGFloat(column * cellW + 4), y: y, width: CGFloat(cellW - 8), height: CGFloat(labelHeight)),
                withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-flow.inline-\(width).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else {
        throw CocoaError(.fileWriteUnknown)
    }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

let isolated = rows.filter { dict($0["planOnly"])["referenceIsolated"] as? Bool == true }.count
let planRows = rows.filter { $0["planOnly"] != nil }.count
let results: [String: Any] = [
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": document["mismatch"] as! String,
        "nonblank": document["nonblank"] as! String,
        "region": region,
        "plate": "top-left 360×180 of the unshifted bitmap. Red is a channel delta above 20. Blue is a delta from 1 through 20.",
        "imagesShifted": false,
        "candidateExceedsReferenceRepeat": "whole-frame delta above 20 against SwiftUI pass a is greater than SwiftUI pass a against pass b",
        "baseline": "UILabel baseline is Core Text on the attributed string placed in the label frame. The SwiftUI figure is a Core Text prediction of the same source string, not a baseline read from the bitmap.",
        "construction": document["construction"] as Any,
    ],
    "emptyRenders": empty,
    "planOnlyReferenceIsolated": isolated,
    "planOnlyRows": planRows,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
let exceeded = rows.filter { ($0["candidateExceedsReferenceRepeat"] as? Bool) == true }.count
print("rows \(rows.count) empty \(empty) plan-only-isolated \(isolated)/\(planRows) exceeding-repeat \(exceeded)")
