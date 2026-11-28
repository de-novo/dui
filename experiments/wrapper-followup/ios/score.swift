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
let region = document["region"] as! [String: Any]
let regionRect = CGRect(x: number(region["x"]!), y: number(region["y"]!), width: number(region["width"]!), height: number(region["height"]!))
let viewports = document["viewports"] as! [[String: Any]]
let cases = document["cases"] as! [[String: Any]]

struct Bitmap {
    var width, height: Int
    var pixels: [RGBA]
    func index(_ x: Int, _ y: Int) -> Int { y * width + x }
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
    // CGImage drawing into this bitmap leaves row 0 at the top of the PNG.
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
            let d = delta(a.pixels[a.index(x, y)], b.pixels[b.index(x, y)])
            if d > 0 { count.any += 1 }
            if d > 20 { count.over20 += 1 }
            if d > count.maxDelta { count.maxDelta = d }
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

struct InkBox {
    var exact: [String: Any]
    var within8: [String: Any]
}

func bounds(_ image: Bitmap, color: RGBA, limit: Int) -> [String: Any] {
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1, n = 0
    for y in 0..<image.height {
        for x in 0..<image.width where delta(image.pixels[image.index(x, y)], color) <= limit {
            n += 1
            minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
        }
    }
    if n == 0 { return ["count": 0, "rect": NSNull()] }
    return ["count": n, "rect": ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]]
}

func sample(_ image: Bitmap, _ x: Int, _ y: Int) -> [Int] {
    guard x >= 0, y >= 0, x < image.width, y < image.height else { return [] }
    let pixel = image.pixels[image.index(x, y)]
    return [Int(pixel.r), Int(pixel.g), Int(pixel.b)]
}

var rows: [[String: Any]] = []
var plateRows: [(label: String, width: Int, reference: Bitmap, candidate: Bitmap)] = []

for item in cases {
    let authored = item["authored"] as! [String: Any]
    let parent = authored["parent"] as! [String: Any]
    let child = authored["child"] as! [String: Any]
    let expected = item["parentLocalVisual"] as! [String: Any]
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(item["id"] as! String)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("uikit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("uikit-\(stem)-b.png"))
        for image in [referenceA, referenceB, candidateA, candidateB] {
            if image.width != width || image.height != height {
                throw CocoaError(.fileReadCorruptFile)
            }
        }
        let sizes = [
            "referenceA": [referenceA.width, referenceA.height],
            "candidateA": [candidateA.width, candidateA.height],
        ]
        let referenceRepeatWhole = compare(referenceA, referenceB, bounds: nil)
        let referenceRepeatRegion = compare(referenceA, referenceB, bounds: regionRect)
        let candidateWhole = compare(referenceA, candidateA, bounds: nil)
        let candidateRegion = compare(referenceA, candidateA, bounds: regionRect)
        let candidateRepeatWhole = compare(candidateA, candidateB, bounds: nil)
        let parentColor = hex(parent["color"] as! String)
        let childColor = hex(child["color"] as! String)
        let childVisual = expected["child"] as! [String: Any]
        let cx = Int(number(childVisual["x"]!) + number(childVisual["width"]!) / 2)
        let cy = Int(number(childVisual["y"]!) + number(childVisual["height"]!) / 2)
        let px = Int(number(parent["x"]!) + number(parent["width"]!) - 8)
        let py = Int(number(parent["y"]!) + number(parent["height"]!) - 8)
        rows.append([
            "id": item["id"] as! String,
            "width": width,
            "height": height,
            "pixelSize": sizes,
            "nonblank": [
                "swiftuiA": nonblank(referenceA),
                "swiftuiB": nonblank(referenceB),
                "uikitA": nonblank(candidateA),
                "uikitB": nonblank(candidateB),
            ],
            "referenceRepeat": ["whole": dict(referenceRepeatWhole), "region360x300": dict(referenceRepeatRegion)],
            "uikitRepeat": ["whole": dict(candidateRepeatWhole)],
            "uikitAgainstSwiftUI": ["whole": dict(candidateWhole), "region360x300": dict(candidateRegion)],
            "candidateExceedsReferenceRepeat": candidateWhole.over20 > referenceRepeatWhole.over20,
            "ink": [
                "swiftuiParentExact": bounds(referenceA, color: parentColor, limit: 0),
                "swiftuiChildExact": bounds(referenceA, color: childColor, limit: 0),
                "uikitParentExact": bounds(candidateA, color: parentColor, limit: 0),
                "uikitChildExact": bounds(candidateA, color: childColor, limit: 0),
                "swiftuiParentWithin8": bounds(referenceA, color: parentColor, limit: 8),
                "swiftuiChildWithin8": bounds(referenceA, color: childColor, limit: 8),
                "uikitParentWithin8": bounds(candidateA, color: parentColor, limit: 8),
                "uikitChildWithin8": bounds(candidateA, color: childColor, limit: 8),
            ],
            "sample": [
                "expectedChildCenter": [cx, cy],
                "swiftuiChildCenter": sample(referenceA, cx, cy),
                "uikitChildCenter": sample(candidateA, cx, cy),
                "expectedParentInterior": [px, py],
                "swiftuiParentInterior": sample(referenceA, px, py),
                "uikitParentInterior": sample(candidateA, px, py),
            ],
            "parentLocalVisual": expected,
        ])
        plateRows.append((stem, width, referenceA, candidateA))
    }
}

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    pixels.reserveCapacity((x1 - x0) * (y1 - y0))
    for y in y0..<y1 {
        for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) }
    }
    return Bitmap(width: x1 - x0, height: y1 - y0, pixels: pixels)
}

let show = CGRect(x: 0, y: 0, width: 220, height: 130)
let labelHeight = 18
let columns = 3
let cellW = Int(show.width)
let cellH = Int(show.height)
let groups = Dictionary(grouping: plateRows, by: { $0.width })
for (width, group) in groups {
    let ordered = group.sorted { $0.label.hasPrefix("positive") && !$1.label.hasPrefix("positive") }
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
        let left = crop(row.reference, show)
        let right = crop(row.candidate, show)
        for y in 0..<min(left.height, right.height) {
            for x in 0..<min(left.width, right.width) {
                let d = delta(left.pixels[left.index(x, y)], right.pixels[right.index(x, y)])
                let pixel = d > 20 ? RGBA(r: 196, g: 32, b: 42, a: 255) : d > 0 ? RGBA(r: 176, g: 176, b: 255, a: 255) : RGBA(r: 255, g: 255, b: 255, a: 255)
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
    let url = output.appendingPathComponent("plate-\(width).png")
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
        "plate": "top-left 220×130, red means channel delta > 20, blue means delta 1 through 20",
        "inkExact": "pixels whose RGB equals the authored color",
        "candidateExceedsReferenceRepeat": "whole-frame delta>20 count against SwiftUI pass a is greater than SwiftUI pass a against pass b",
    ],
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys])
    .write(to: output.appendingPathComponent("results.json"))
let exceeded = rows.filter { ($0["candidateExceedsReferenceRepeat"] as! Bool) }.count
print("rows \(rows.count) exceeding-repeat \(exceeded)")
