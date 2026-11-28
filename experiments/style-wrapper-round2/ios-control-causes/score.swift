import AppKit
import CryptoKit
import Foundation
import UniformTypeIdentifiers

struct RGBA { var r, g, b, a: UInt8 }

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
try FileManager.default.createDirectory(at: output, withIntermediateDirectories: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let rendered = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any]
let renders = rendered["renders"] as! [[String: Any]]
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
}

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as? String ?? "" }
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

func sha256(_ url: URL) throws -> String {
    let digest = SHA256.hash(data: try Data(contentsOf: url))
    return digest.map { String(format: "%02x", $0) }.joined()
}

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}

func nonblank(_ pixel: RGBA) -> Bool { pixel.r < 250 || pixel.g < 250 || pixel.b < 250 }
func nonblankCount(_ image: Bitmap) -> Int { image.pixels.reduce(0) { $0 + (nonblank($1) ? 1 : 0) } }

struct DiffCount { var any = 0, over20 = 0, maxDelta = 0, area = 0 }

func pack(_ count: DiffCount) -> [String: Any] {
    ["pixels": count.area, "deltaOver0": count.any, "deltaOver20": count.over20, "maxDelta": count.maxDelta]
}

func cgRect(_ value: Any?) -> CGRect? {
    let row = dict(value)
    guard row["width"] != nil, row["height"] != nil else { return nil }
    return CGRect(x: number(row["x"]!), y: number(row["y"]!), width: number(row["width"]!), height: number(row["height"]!))
}

func rectJSON(_ rect: CGRect) -> [String: Double] {
    ["x": rect.origin.x, "y": rect.origin.y, "width": rect.size.width, "height": rect.size.height]
}

func unionRect(_ a: CGRect?, _ b: CGRect?) -> CGRect? {
    switch (a, b) {
    case let (a?, b?): return a.union(b)
    case let (a?, nil): return a
    case let (nil, b?): return b
    default: return nil
    }
}

func hits(_ rect: CGRect?, _ x: Int, _ y: Int) -> Bool {
    guard let rect, rect.width > 0, rect.height > 0 else { return false }
    return rect.intersects(CGRect(x: x, y: y, width: 1, height: 1))
}

func inkBounds(_ image: Bitmap) -> CGRect? {
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1
    for y in 0..<image.height {
        for x in 0..<image.width where nonblank(image.pixels[image.index(x, y)]) {
            minX = min(minX, x)
            minY = min(minY, y)
            maxX = max(maxX, x)
            maxY = max(maxY, y)
        }
    }
    if maxX < 0 { return nil }
    return CGRect(x: minX, y: minY, width: maxX - minX + 1, height: maxY - minY + 1)
}

func renderRecord(_ id: String, _ width: Int, _ pass: String) -> [String: Any] {
    renders.first { ($0["id"] as? String) == id && Int(number($0["width"]!)) == width && ($0["pass"] as? String) == pass }!
}

func geometry(_ record: [String: Any], _ arm: String) -> [String: Any] {
    dict(dict(record[arm])["semantic"])["geometry"] as? [String: Any] ?? [:]
}

func semantic(_ record: [String: Any], _ arm: String) -> [String: Any] {
    dict(dict(record[arm])["semantic"])
}

func chooseControl(_ geometry: [String: Any], _ ink: CGRect?, _ viewport: CGSize) -> [String: Any] {
    var frames: [(CGRect, String)] = []
    func add(_ value: Any?, _ name: String) {
        guard let rect = cgRect(value), rect.width > 1, rect.height > 1 else { return }
        if rect.width * rect.height > viewport.width * viewport.height * 0.5 { return }
        frames.append((rect, name))
    }
    add(geometry["control"], "control")
    for item in list(geometry["ancestors"]) {
        let row = dict(item)
        add(row["frame"], text(row["class"]))
    }
    guard let ink else {
        if let control = cgRect(geometry["control"]) {
            return ["rect": rectJSON(control), "source": "control", "containsInk": false, "slop": 2]
        }
        return ["source": "missing", "containsInk": false, "slop": 2]
    }
    let containing = frames.filter { $0.0.insetBy(dx: -2, dy: -2).contains(ink) }
    if let best = containing.min(by: { $0.0.width * $0.0.height < $1.0.width * $1.0.height }) {
        return ["rect": rectJSON(best.0), "source": best.1, "containsInk": true, "slop": 2]
    }
    return ["rect": rectJSON(ink), "source": "ink-bounds-fallback", "containsInk": true, "slop": 2]
}

func regions(_ reference: Bitmap, _ candidate: Bitmap, _ referenceText: CGRect?, _ candidateText: CGRect?, _ referenceControl: CGRect?, _ candidateControl: CGRect?) -> [String: Any] {
    let textUnion = unionRect(referenceText, candidateText)
    let controlUnion = unionRect(referenceControl, candidateControl)
    var whole = DiffCount()
    var text = DiffCount()
    var chrome = DiffCount()
    var outside = DiffCount()
    var referenceTextCount = DiffCount()
    var candidateTextCount = DiffCount()
    var referenceChromeCount = DiffCount()
    var candidateChromeCount = DiffCount()
    var darkReference = 0
    var darkCandidate = 0
    for y in 0..<reference.height {
        for x in 0..<reference.width {
            let left = reference.pixels[reference.index(x, y)]
            let right = candidate.pixels[candidate.index(x, y)]
            let difference = delta(left, right)
            func bump(_ count: inout DiffCount) {
                count.area += 1
                if difference > 0 { count.any += 1 }
                if difference > 20 { count.over20 += 1 }
                if difference > count.maxDelta { count.maxDelta = difference }
            }
            bump(&whole)
            let inText = hits(textUnion, x, y)
            let inControl = hits(controlUnion, x, y)
            if inText { bump(&text) }
            else if inControl { bump(&chrome) }
            else { bump(&outside) }
            if hits(referenceText, x, y) { bump(&referenceTextCount) }
            if hits(candidateText, x, y) { bump(&candidateTextCount) }
            if hits(referenceControl, x, y) && !hits(referenceText, x, y) { bump(&referenceChromeCount) }
            if hits(candidateControl, x, y) && !hits(candidateText, x, y) { bump(&candidateChromeCount) }
            if hits(referenceText, x, y) && max(left.r, left.g, left.b) < 80 { darkReference += 1 }
            if hits(candidateText, x, y) && max(right.r, right.g, right.b) < 80 { darkCandidate += 1 }
        }
    }
    let sum = text.over20 + chrome.over20 + outside.over20
    return [
        "whole": pack(whole),
        "text": pack(text),
        "chrome": pack(chrome),
        "outside": pack(outside),
        "partitionSumsToWhole": sum == whole.over20,
        "referenceText": pack(referenceTextCount),
        "candidateText": pack(candidateTextCount),
        "referenceChrome": pack(referenceChromeCount),
        "candidateChrome": pack(candidateChromeCount),
        "darkPixelsInTextRect": ["swiftui": darkReference, "uikit": darkCandidate, "maxChannel": 80],
        "rule": "text is the union of the measured visible text rects. chrome is the union of the chosen control rects outside that text. outside is the rest. The control rect is the smallest recorded view frame that contains the arm's ink, expanded by 2 points. It is not a pixel-fit constant.",
    ]
}

func compareImages(_ a: Bitmap, _ b: Bitmap, _ bounds: CGRect?) -> DiffCount {
    var count = DiffCount()
    var limit = CGRect(x: 0, y: 0, width: min(a.width, b.width), height: min(a.height, b.height))
    if let bounds { limit = limit.intersection(bounds) }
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

struct PlateCell {
    var id: String
    var line: String
    var reference: Bitmap
    var candidate: Bitmap
}

var rows: [[String: Any]] = []
var plates: [Int: [PlateCell]] = [:]

for item in cases {
    let id = item["id"] as! String
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(id)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("uikit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("uikit-\(stem)-b.png"))
        for image in [referenceA, referenceB, candidateA, candidateB] where image.width != width || image.height != height {
            throw CocoaError(.fileReadCorruptFile)
        }
        let recordA = renderRecord(id, width, "a")
        let recordB = renderRecord(id, width, "b")
        let referenceGeometry = geometry(recordA, "swiftui")
        let candidateGeometry = geometry(recordA, "uikit")
        let referenceInk = inkBounds(referenceA)
        let candidateInk = inkBounds(candidateA)
        let referenceControl = chooseControl(referenceGeometry, referenceInk, CGSize(width: width, height: height))
        let candidateControl = chooseControl(candidateGeometry, candidateInk, CGSize(width: width, height: height))
        let referenceText = cgRect(referenceGeometry["text"])
        let candidateText = cgRect(candidateGeometry["text"])
        let regionCounts = regions(
            referenceA, candidateA, referenceText, candidateText,
            cgRect(referenceControl["rect"]), cgRect(candidateControl["rect"]))
        let referenceRepeat = compareImages(referenceA, referenceB, nil)
        let candidateRepeat = compareImages(candidateA, candidateB, nil)
        let against = compareImages(referenceA, candidateA, nil)
        let regionAgainst = compareImages(referenceA, candidateA, regionRect)
        let referenceInstanceA = text(referenceGeometry["instance"])
        let candidateInstanceA = text(candidateGeometry["instance"])
        let referenceInstanceB = text(geometry(recordB, "swiftui")["instance"])
        let candidateInstanceB = text(geometry(recordB, "uikit")["instance"])
        var row: [String: Any] = [
            "id": id,
            "role": item["role"] as! String,
            "meaning": item["meaning"] as! String,
            "width": width,
            "height": height,
            "location": semantic(recordA, "swiftui")["location"] as Any,
            "nonblank": [
                "swiftuiA": nonblankCount(referenceA),
                "swiftuiB": nonblankCount(referenceB),
                "uikitA": nonblankCount(candidateA),
                "uikitB": nonblankCount(candidateB),
            ],
            "sha256": [
                "swiftuiA": try sha256(source.appendingPathComponent("swiftui-\(stem)-a.png")),
                "swiftuiB": try sha256(source.appendingPathComponent("swiftui-\(stem)-b.png")),
                "uikitA": try sha256(source.appendingPathComponent("uikit-\(stem)-a.png")),
                "uikitB": try sha256(source.appendingPathComponent("uikit-\(stem)-b.png")),
            ],
            "referenceRepeat": pack(referenceRepeat),
            "candidateRepeat": pack(candidateRepeat),
            "candidateAgainstReference": ["whole": pack(against), "region360x300": pack(regionAgainst)],
            "candidateExceedsReferenceRepeat": against.over20 > referenceRepeat.over20,
            "regions": regionCounts,
            "inkBounds": [
                "swiftui": referenceInk.map(rectJSON) as Any? ?? NSNull(),
                "uikit": candidateInk.map(rectJSON) as Any? ?? NSNull(),
            ],
            "chosenControl": ["swiftui": referenceControl, "uikit": candidateControl],
            "measured": [
                "swiftui": measured(referenceGeometry),
                "uikit": measured(candidateGeometry),
            ],
            "independentInstances": [
                "swiftui": !referenceInstanceA.isEmpty && referenceInstanceA != referenceInstanceB,
                "uikit": !candidateInstanceA.isEmpty && candidateInstanceA != candidateInstanceB,
            ],
            "dispatch": [
                "swiftuiA": semantic(recordA, "swiftui")["dispatch"] as Any,
                "swiftuiB": semantic(recordB, "swiftui")["dispatch"] as Any,
                "uikitA": semantic(recordA, "uikit")["dispatch"] as Any,
                "uikitB": semantic(recordB, "uikit")["dispatch"] as Any,
            ],
            "trace": item["trace"] as Any,
        ]
        if let planOnly = item["planOnly"] as? [String: Any] { row["planOnly"] = planOnly }
        rows.append(row)
        var stored = plates[width] ?? []
        let lineNumber = dict(semantic(recordA, "swiftui")["location"])["line"]
        let line = lineNumber.map { "plan.mjs:\(($0 as? NSNumber)?.stringValue ?? String(describing: $0))" } ?? ""
        stored.append(PlateCell(id: id, line: line, reference: referenceA, candidate: candidateA))
        plates[width] = stored
        _ = candidateB
    }
}

func measured(_ geometry: [String: Any]) -> [String: Any] {
    let configuration = dict(geometry["configuration"])
    return [
        "class": geometry["class"] as Any? ?? NSNull(),
        "font": geometry["font"] as Any? ?? NSNull(),
        "baseline": geometry["baseline"] as Any? ?? NSNull(),
        "baselineFromControlTop": geometry["baselineFromControlTop"] as Any? ?? NSNull(),
        "textInsetFromControl": geometry["textInsetFromControl"] as Any? ?? NSNull(),
        "control": geometry["control"] as Any? ?? NSNull(),
        "text": geometry["text"] as Any? ?? NSNull(),
        "textRect": geometry["textRect"] as Any? ?? NSNull(),
        "placeholderRect": geometry["placeholderRect"] as Any? ?? NSNull(),
        "borderRect": geometry["borderRect"] as Any? ?? NSNull(),
        "borderStyle": geometry["borderStyle"] as Any? ?? NSNull(),
        "visibleGlyphSource": geometry["visibleGlyphSource"] as Any? ?? NSNull(),
        "contentEdgeInsets": geometry["contentEdgeInsets"] as Any? ?? NSNull(),
        "intrinsicContentSize": geometry["intrinsicContentSize"] as Any? ?? NSNull(),
        "buttonModel": geometry["buttonModel"] as Any? ?? NSNull(),
        "title": geometry["title"] as Any? ?? geometry["textValue"] as Any? ?? NSNull(),
        "buttonType": geometry["buttonType"] as Any? ?? NSNull(),
        "enabled": geometry["enabled"] as Any? ?? NSNull(),
        "alpha": geometry["alpha"] as Any? ?? NSNull(),
        "configuration": configuration.isEmpty ? NSNull() : [
            "assigned": configuration["assigned"] as Any,
            "contentInsets": configuration["contentInsets"] as Any? ?? NSNull(),
            "cornerStyle": configuration["cornerStyle"] as Any? ?? NSNull(),
            "buttonSize": configuration["buttonSize"] as Any? ?? NSNull(),
            "backgroundCornerRadius": configuration["backgroundCornerRadius"] as Any? ?? NSNull(),
            "backgroundStrokeWidth": configuration["backgroundStrokeWidth"] as Any? ?? NSNull(),
            "titlePadding": configuration["titlePadding"] as Any? ?? NSNull(),
        ],
        "ancestors": geometry["ancestors"] as Any? ?? NSNull(),
    ]
}

func rowPair(_ id: String, _ width: Int) -> [String: Any] {
    rows.first { ($0["id"] as? String) == id && Int(number($0["width"]!)) == width }!
}

func sameNumber(_ left: Any?, _ right: Any?) -> Bool {
    guard let left, let right, !(left is NSNull), !(right is NSNull) else { return false }
    return number(left) == number(right)
}

func sameBool(_ left: Any?, _ right: Any?) -> Bool {
    func read(_ value: Any?) -> Bool? {
        if value is NSNull { return nil }
        if let value = value as? Bool { return value }
        if let value = value as? NSNumber { return value.boolValue }
        return nil
    }
    guard let left = read(left), let right = read(right) else { return false }
    return left == right
}

var comparisons: [[String: Any]] = []
for item in list(document["comparisons"]) {
    let spec = dict(item)
    let from = text(spec["from"])
    let to = text(spec["to"])
    var perWidth: [[String: Any]] = []
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let fromReference = try loadPNG(source.appendingPathComponent("swiftui-\(from)-\(width)-a.png"))
        let toReference = try loadPNG(source.appendingPathComponent("swiftui-\(to)-\(width)-a.png"))
        let fromCandidate = try loadPNG(source.appendingPathComponent("uikit-\(from)-\(width)-a.png"))
        let toCandidate = try loadPNG(source.appendingPathComponent("uikit-\(to)-\(width)-a.png"))
        var entry: [String: Any] = [
            "width": width,
            "swiftui": pack(compareImages(fromReference, toReference, nil)),
            "uikit": pack(compareImages(fromCandidate, toCandidate, nil)),
        ]
        if text(spec["id"]) == "plan-value" {
            let empty = text(spec["emptySibling"])
            let emptyCandidate = try loadPNG(source.appendingPathComponent("uikit-\(empty)-\(width)-a.png"))
            entry["uikitMatchesEmptySibling"] = pack(compareImages(toCandidate, emptyCandidate, nil))
            entry["swiftuiHeldAgainstFrom"] = entry["swiftui"] as Any
        }
        if let holds = spec["holds"] as? [String] {
            let left = rowPair(from, width)
            let right = rowPair(to, width)
            var held: [String: Bool] = [:]
            for field in holds {
                held[field] = holdEqual(left, right, field)
            }
            entry["held"] = held
            entry["resolvedInsets"] = [
                "from": dict(dict(left["measured"])["uikit"])["configuration"],
                "to": dict(dict(right["measured"])["uikit"])["configuration"],
            ]
        }
        perWidth.append(entry)
    }
    comparisons.append(["id": spec["id"] as Any, "from": from, "to": to, "isolates": spec["isolates"] as Any, "widths": perWidth])
}

func holdEqual(_ left: [String: Any], _ right: [String: Any], _ field: String) -> Bool {
    let a = dict(dict(left["measured"])["uikit"])
    let b = dict(dict(right["measured"])["uikit"])
    switch field {
    case "fontSize":
        return sameNumber(dict(a["font"])["pointSize"], dict(b["font"])["pointSize"])
    case "buttonModel":
        return text(a["buttonModel"]) == text(b["buttonModel"]) && !text(a["buttonModel"]).isEmpty
    case "enabled":
        return sameBool(a["enabled"], b["enabled"])
    case "label":
        return text(a["title"]) == text(b["title"]) && text(a["title"]) == "Save"
    default:
        return false
    }
}

for viewport in viewports {
    let width = Int(number(viewport["width"]!))
    let height = Int(number(viewport["height"]!))
    let cells = plates[width] ?? []
    try writePlate(cells, cell: CGSize(width: width, height: height), name: "plate-whole-\(width).png", crop: nil)
    try writePlate(cells, cell: CGSize(width: plateCrop.width, height: plateCrop.height), name: "plate-crop-\(width).png", crop: plateCrop)
}

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX))
    let y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX))
    let y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    pixels.reserveCapacity(max(0, x1 - x0) * max(0, y1 - y0))
    for y in y0..<y1 {
        for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) }
    }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

func writePlate(_ cells: [PlateCell], cell: CGSize, name: String, crop cropRect: CGRect?) throws {
    let labelHeight = 22
    let cellW = Int(cell.width)
    let cellH = Int(cell.height)
    let columns = 3
    let plateW = columns * cellW
    let plateH = cells.count * (cellH + labelHeight)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in cells.enumerated() {
        let top = rowIndex * (cellH + labelHeight) + labelHeight
        let leftImage = cropRect.map { crop(row.reference, $0) } ?? row.reference
        let rightImage = cropRect.map { crop(row.candidate, $0) } ?? row.candidate
        let images = [leftImage, rightImage]
        for (column, image) in images.enumerated() {
            let drawW = min(cellW, image.width)
            let drawH = min(cellH, image.height)
            for y in 0..<drawH {
                for x in 0..<drawW { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) }
            }
        }
        for y in 0..<min(leftImage.height, rightImage.height, cellH) {
            for x in 0..<min(leftImage.width, rightImage.width, cellW) {
                let difference = delta(leftImage.pixels[leftImage.index(x, y)], rightImage.pixels[rightImage.index(x, y)])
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
    let font = NSFont.systemFont(ofSize: 12)
    let style = NSMutableParagraphStyle()
    style.lineBreakMode = .byTruncatingTail
    let attributes: [NSAttributedString.Key: Any] = [.font: font, .foregroundColor: NSColor.black, .paragraphStyle: style]
    for (rowIndex, row) in cells.enumerated() {
        let y = CGFloat(rowIndex * (cellH + labelHeight))
        let titles = [
            "\(row.id) SwiftUI  \(row.line)",
            "UIKit plan.fields",
            "delta >20 red, 1–20 blue",
        ]
        for (column, title) in titles.enumerated() {
            (title as NSString).draw(
                in: CGRect(x: CGFloat(column * cellW + 4), y: y, width: CGFloat(cellW - 8), height: CGFloat(labelHeight)),
                withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent(name)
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
        "plateCrop": plateRect,
        "wholePlate": "full viewport, SwiftUI, UIKit, diff",
        "imagesShifted": false,
        "referenceInput": document["referenceInput"] as! String,
        "candidateInput": document["candidateInput"] as! String,
        "darkPixel": "max RGB channel below 80 inside the measured text rect. The threshold is a counter, not a drawing constant.",
        "controlChoice": "smallest recorded view frame containing that arm's nonblank ink, with 2 points of slack, ignoring frames larger than half the viewport",
    ],
    "screen": rendered["screen"] as Any,
    "simulatedUserTouch": rendered["simulatedUserTouch"] as Any,
    "rows": rows,
    "comparisons": comparisons,
]

let data = try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys])
try data.write(to: output.appendingPathComponent("results.json"))
print("scored \(rows.count) rows")
