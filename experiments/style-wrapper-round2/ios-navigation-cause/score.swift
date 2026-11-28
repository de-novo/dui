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
let plateSpec = document["plate"] as! [String: Any]
let plateRect = CGRect(x: number(plateSpec["x"]!), y: number(plateSpec["y"]!), width: number(plateSpec["width"]!), height: number(plateSpec["height"]!))
let arms = document["arms"] as! [[String: Any]]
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

func boolean(_ value: Any?) -> Bool {
    if let value = value as? Bool { return value }
    if let value = value as? NSNumber { return value.boolValue }
    return false
}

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

func blankPixel(_ pixel: RGBA) -> Bool { pixel.r >= 250 && pixel.g >= 250 && pixel.b >= 250 }

func nonblank(_ image: Bitmap) -> Int {
    image.pixels.reduce(0) { $0 + (blankPixel($1) ? 0 : 1) }
}

struct DiffCount {
    var any = 0
    var over20 = 0
    var maxDelta = 0
    var area = 0
}

func dict(_ count: DiffCount) -> [String: Any] {
    [
        "pixels": count.area,
        "deltaOver0": count.any,
        "deltaOver20": count.over20,
        "maxDelta": count.maxDelta,
        "ratioOver20": count.area == 0 ? 0 : Double(count.over20) / Double(count.area),
    ]
}

func side(_ record: [String: Any]?, _ arm: String) -> [String: Any] {
    let rendered = record?[arm] as? [String: Any]
    return rendered?["semantic"] as? [String: Any] ?? [:]
}

func geometry(_ record: [String: Any]?, _ arm: String) -> [String: Any] {
    side(record, arm)["geometry"] as? [String: Any] ?? [:]
}

func box(_ value: Any?) -> [String: Any] {
    value as? [String: Any] ?? [:]
}

func covers(_ x: Int, _ y: Int, _ rect: CGRect) -> Bool {
    let x0 = Int(rect.minX.rounded(.down))
    let y0 = Int(rect.minY.rounded(.down))
    let x1 = Int(rect.maxX.rounded(.up))
    let y1 = Int(rect.maxY.rounded(.up))
    return x >= x0 && y >= y0 && x < x1 && y < y1
}

func bandRects(_ record: [String: Any]?, _ arm: String, _ image: Bitmap) -> [CGRect] {
    let spec = geometry(record, arm)
    var rects: [CGRect] = []
    let top = box(spec["topView"])
    if !top.isEmpty {
        let y = number(top["y"]!)
        let height = number(top["height"]!)
        if y > 0 { rects.append(CGRect(x: 0, y: 0, width: CGFloat(image.width), height: y)) }
        let bottom = y + height
        if bottom < Double(image.height) { rects.append(CGRect(x: 0, y: bottom, width: CGFloat(image.width), height: Double(image.height) - bottom)) }
    }
    let bar = box(spec["bar"])
    if boolean(bar["present"]) && !boolean(bar["hidden"]) && number(bar["height"]!) > 0 {
        rects.append(CGRect(x: number(bar["x"]!), y: number(bar["y"]!), width: number(bar["width"]!), height: number(bar["height"]!)))
    }
    return rects
}

func inBand(_ x: Int, _ y: Int, _ rects: [CGRect]) -> Bool {
    for rect in rects where covers(x, y, rect) { return true }
    return false
}

func whiteRun(_ image: Bitmap, fromTop: Bool) -> Int {
    var rows = 0
    let range: [Int] = fromTop ? Array(0..<image.height) : Array(stride(from: image.height - 1, through: 0, by: -1))
    for y in range {
        var white = true
        for x in 0..<image.width {
            if !blankPixel(image.pixels[image.index(x, y)]) { white = false; break }
        }
        if !white { break }
        rows += 1
    }
    return rows
}

func ownBand(_ image: Bitmap, _ rects: [CGRect]) -> [String: Any] {
    var area = 0
    var blank = 0
    for y in 0..<image.height {
        for x in 0..<image.width where inBand(x, y, rects) {
            area += 1
            if blankPixel(image.pixels[image.index(x, y)]) { blank += 1 }
        }
    }
    return ["pixels": area, "blank": blank, "nonblank": area - blank]
}

func strings(_ value: Any?) -> [String] {
    value as? [String] ?? []
}

func sameList(_ actual: Any?, _ expected: Any?) -> Bool {
    let left = actual as? [String] ?? []
    let right = expected as? [String] ?? []
    return left == right
}

func edge(_ spec: [String: Any], _ key: String) -> Double {
    let part = box(spec[key])
    guard !part.isEmpty, part[key == "bar" ? "height" : "y"] != nil else { return -1 }
    if key == "bar" { return boolean(part["present"]) && !boolean(part["hidden"]) ? number(part["height"]!) : 0 }
    return number(part["y"]!)
}

struct PlateRow {
    var label: String
    var width: Int
    var reference: Bitmap
    var candidate: Bitmap
}

var plateRows: [PlateRow] = []
var rows: [[String: Any]] = []
var failedChecks = 0

for item in arms {
    let id = item["id"] as! String
    let expect = item["expect"] as! [String: Any]
    let authored = item["authored"] as! [String: Any]
    let plan = item["plan"] as! [String: Any]
    let sourceProbe = authored["probe"] as! [String: Any]
    let planProbe = plan["probe"] as! [String: Any]
    for viewport in document["viewports"] as! [[String: Any]] {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(id)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("uikit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("uikit-\(stem)-b.png"))
        for image in [referenceA, referenceB, candidateA, candidateB] where image.width != width || image.height != height {
            throw CocoaError(.coderInvalidValue)
        }
        let recordA = semanticIndex["\(stem)-a"]
        let recordB = semanticIndex["\(stem)-b"]
        let swiftRects = bandRects(recordA, "swiftui", referenceA)
        let kitRects = bandRects(recordA, "uikit", candidateA)
        let union = swiftRects + kitRects
        var whole = DiffCount()
        var regionCount = DiffCount()
        var band = DiffCount()
        var remaining = DiffCount()
        var repeatSwift = DiffCount()
        var repeatKit = DiffCount()
        var remainingMax = 0
        whole.area = width * height
        repeatSwift.area = whole.area
        repeatKit.area = whole.area
        let regionLimit = regionRect.intersection(CGRect(x: 0, y: 0, width: width, height: height))
        regionCount.area = Int(regionLimit.width) * Int(regionLimit.height)
        for y in 0..<height {
            for x in 0..<width {
                let left = referenceA.pixels[referenceA.index(x, y)]
                let right = candidateA.pixels[candidateA.index(x, y)]
                let difference = delta(left, right)
                if difference > 0 { whole.any += 1 }
                if difference > 20 { whole.over20 += 1 }
                if difference > whole.maxDelta { whole.maxDelta = difference }
                let repeatDifference = delta(left, referenceB.pixels[referenceB.index(x, y)])
                if repeatDifference > 0 { repeatSwift.any += 1 }
                if repeatDifference > 20 { repeatSwift.over20 += 1 }
                if repeatDifference > repeatSwift.maxDelta { repeatSwift.maxDelta = repeatDifference }
                let kitDifference = delta(right, candidateB.pixels[candidateB.index(x, y)])
                if kitDifference > 0 { repeatKit.any += 1 }
                if kitDifference > 20 { repeatKit.over20 += 1 }
                if kitDifference > repeatKit.maxDelta { repeatKit.maxDelta = kitDifference }
                if regionLimit.contains(CGPoint(x: x, y: y)) {
                    if difference > 0 { regionCount.any += 1 }
                    if difference > 20 { regionCount.over20 += 1 }
                    if difference > regionCount.maxDelta { regionCount.maxDelta = difference }
                }
                if inBand(x, y, union) {
                    band.area += 1
                    if difference > 0 { band.any += 1 }
                    if difference > 20 { band.over20 += 1 }
                    if difference > band.maxDelta { band.maxDelta = difference }
                } else if difference > remainingMax {
                    remainingMax = difference
                }
            }
        }
        remaining.area = whole.area - band.area
        remaining.any = whole.any - band.any
        remaining.over20 = whole.over20 - band.over20
        remaining.maxDelta = remainingMax

        func checkArm(_ arm: String, _ probe: [String: Any], _ fields: [String: Any]) -> [[String: Any]] {
            let actual = side(recordA, arm)
            let expected = expect[arm] as! [String: Any]
            let pairs: [(String, Bool)] = [
                ("visible", (actual["visible"] as? String) == expected["visible"] as? String),
                ("readings", sameList(actual["readings"], expected["readings"])),
                ("install", (actual["install"] as? String) == expected["install"] as? String),
                ("pushed", boolean(actual["pushed"]) == boolean(expected["pushed"])),
                ("destination", (actual["destination"] as? String) == fields["destination"] as? String),
                ("argument", (actual["argument"] as? String) == "oak"),
                ("probeBar", (actual["probeBar"] as? String) == probe["bar"] as? String),
                ("probeUnderlap", (actual["probeUnderlap"] as? String) == probe["underlap"] as? String),
            ]
            return pairs.map { name, pass in
                if !pass { failedChecks += 1 }
                return [
                    "field": name,
                    "pass": pass,
                    "expected": expected[name] ?? probe[name == "probeBar" ? "bar" : name == "probeUnderlap" ? "underlap" : name] ?? fields[name] ?? "oak",
                    "actual": actual[name] ?? NSNull(),
                ]
            }
        }
        var checks = checkArm("swiftui", sourceProbe, ["destination": authored["destination"] as! String])
        checks += checkArm("uikit", planProbe, (plan["fields"] as! [String: Any]))
        let hostedPass = boolean(side(recordA, "uikit")["probeHosted"]) == boolean(planProbe["hosted"])
        if !hostedPass { failedChecks += 1 }
        checks.append([
            "field": "probeHosted",
            "pass": hostedPass,
            "expected": planProbe["hosted"] as Any,
            "actual": side(recordA, "uikit")["probeHosted"] ?? NSNull(),
        ])
        let swiftScope = side(recordA, "swiftui")["scope"] as? String
        let kitScope = side(recordA, "uikit")["scope"] as? String
        let swiftNative = swiftScope == "navigation-top"
        let kitNative = kitScope == "navigation-top"
        if !swiftNative { failedChecks += 1 }
        if !kitNative { failedChecks += 1 }
        checks.append(["field": "swiftui-scope", "pass": swiftNative, "expected": "navigation-top", "actual": swiftScope ?? "missing"])
        checks.append(["field": "uikit-scope", "pass": kitNative, "expected": "navigation-top", "actual": kitScope ?? "missing"])

        let swiftGeo = geometry(recordA, "swiftui")
        let kitGeo = geometry(recordA, "uikit")
        let swiftGeoB = geometry(recordB, "swiftui")
        let kitGeoB = geometry(recordB, "uikit")
        let stable = edge(swiftGeo, "topView") == edge(swiftGeoB, "topView")
            && edge(kitGeo, "topView") == edge(kitGeoB, "topView")
            && edge(swiftGeo, "bar") == edge(swiftGeoB, "bar")
            && edge(kitGeo, "bar") == edge(kitGeoB, "bar")
        rows.append([
            "id": id,
            "factor": item["factor"] as! String,
            "assertion": item["assertion"] as! String,
            "width": width,
            "height": height,
            "nonblank": [
                "swiftuiA": nonblank(referenceA),
                "swiftuiB": nonblank(referenceB),
                "uikitA": nonblank(candidateA),
                "uikitB": nonblank(candidateB),
            ],
            "blank": [
                "swiftuiA": width * height - nonblank(referenceA),
                "uikitA": width * height - nonblank(candidateA),
            ],
            "referenceRepeat": dict(repeatSwift),
            "uikitRepeat": dict(repeatKit),
            "whole": dict(whole),
            "region": dict(regionCount),
            "band": dict(band),
            "remaining": dict(remaining),
            "candidateExceedsReferenceRepeat": whole.over20 > repeatSwift.over20,
            "pixelWhiteRun": [
                "swiftuiTop": whiteRun(referenceA, fromTop: true),
                "swiftuiBottom": whiteRun(referenceA, fromTop: false),
                "uikitTop": whiteRun(candidateA, fromTop: true),
                "uikitBottom": whiteRun(candidateA, fromTop: false),
            ],
            "ownBand": [
                "swiftui": ownBand(referenceA, swiftRects),
                "uikit": ownBand(candidateA, kitRects),
            ],
            "geometryStable": stable,
            "geometry": ["swiftui": swiftGeo, "uikit": kitGeo],
            "checks": checks,
        ])
        plateRows.append(PlateRow(label: id, width: width, reference: referenceA, candidate: candidateA))
    }
}

var matrixIndex: [Int: [String: Any]] = [:]
for row in rows where (row["id"] as! String) == "matrix" {
    matrixIndex[row["width"] as! Int] = row
}
for index in rows.indices {
    let width = rows[index]["width"] as! Int
    guard let baseline = matrixIndex[width] else { continue }
    func over(_ row: [String: Any], _ key: String) -> Int {
        ((row[key] as! [String: Any])["deltaOver20"] as! NSNumber).intValue
    }
    rows[index]["versusMatrix"] = [
        "whole": over(rows[index], "whole") - over(baseline, "whole"),
        "band": over(rows[index], "band") - over(baseline, "band"),
        "remaining": over(rows[index], "remaining") - over(baseline, "remaining"),
    ]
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

let labelHeight = 18
let cellW = Int(plateRect.width)
let cellH = Int(plateRect.height)
let columns = 3
for width in [390, 1440] {
    let ordered = plateRows.filter { $0.width == width }
    let plateW = columns * cellW
    let plateH = ordered.count * (cellH + labelHeight)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in ordered.enumerated() {
        let top = rowIndex * (cellH + labelHeight) + labelHeight
        let images = [crop(row.reference, plateRect), crop(row.candidate, plateRect)]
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
        let titles = ["\(row.label) SwiftUI", "UIKit", "delta > 20 red, 1...20 blue"]
        for (column, title) in titles.enumerated() {
            (title as NSString).draw(in: CGRect(x: CGFloat(column * cellW + 4), y: y, width: CGFloat(cellW - 8), height: CGFloat(labelHeight)), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-paired-\(width).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else {
        throw CocoaError(.fileWriteUnknown)
    }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

let results: [String: Any] = [
    "meaning": "navigation.destination",
    "oracle": document["oracle"] as! String,
    "rule": document["rule"] as! String,
    "failedChecks": failedChecks,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys])
    .write(to: output.appendingPathComponent("results.json"))

print("arm\twidth\tswiftBlank\tkitBlank\twhole\tband\tremain\tswiftTop\tkitTop\tswiftBar\tkitBar\tswiftSafe\tkitSafe\tswiftRun\tkitRun\tswiftInstall\tkitInstall\texceeds")
for row in rows {
    let geo = row["geometry"] as! [String: Any]
    func part(_ arm: String, _ key: String) -> [String: Any] {
        box(box(geo[arm])[key])
    }
    func num(_ arm: String, _ key: String, _ field: String) -> String {
        let value = part(arm, key)[field]
        if value == nil { return "-" }
        return String(format: "%.1f", number(value!))
    }
    func safe(_ arm: String) -> String {
        let insets = box(part(arm, "topView")["safeArea"])
        if insets["top"] == nil { return "-" }
        return String(format: "%.1f", number(insets["top"]!))
    }
    let blank = row["blank"] as! [String: Any]
    let whole = (row["whole"] as! [String: Any])["deltaOver20"]!
    let band = (row["band"] as! [String: Any])["deltaOver20"]!
    let remain = (row["remaining"] as! [String: Any])["deltaOver20"]!
    let run = row["pixelWhiteRun"] as! [String: Any]
    let swift = side(semanticIndex["\(row["id"] as! String)-\(row["width"] as! Int)-a"], "swiftui")
    let kit = side(semanticIndex["\(row["id"] as! String)-\(row["width"] as! Int)-a"], "uikit")
    print("\(row["id"] as! String)\t\(row["width"] as! Int)\t\(blank["swiftuiA"]!)\t\(blank["uikitA"]!)\t\(whole)\t\(band)\t\(remain)\t\(num("swiftui", "topView", "y"))\t\(num("uikit", "topView", "y"))\t\(num("swiftui", "bar", "height"))\t\(num("uikit", "bar", "height"))\t\(safe("swiftui"))\t\(safe("uikit"))\t\(run["swiftuiTop"]!)\t\(run["uikitTop"]!)\t\(swift["install"] ?? "-")\t\(kit["install"] ?? "-")\t\(row["candidateExceedsReferenceRepeat"] as! Bool)")
}
print("rows \(rows.count) failed-checks \(failedChecks)")
