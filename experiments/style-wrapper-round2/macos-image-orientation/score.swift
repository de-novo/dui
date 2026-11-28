import AppKit
import Foundation
import ImageIO
import UniformTypeIdentifiers

struct RGBA { var r, g, b, a: UInt8 }

struct Bitmap {
    var width, height: Int
    var pixels: [RGBA]
    func at(_ x: Int, _ y: Int) -> RGBA? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        return pixels[y * width + x]
    }
}

enum ReaderMode { case direct, yDown }

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
let plan = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let rendered = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any]
let host = rendered["host"] as! [String: Any]
let records = rendered["renders"] as! [[String: Any]]
let asset = loadCG(source.appendingPathComponent("asset-marks.png"))
let reader = try bindReader(asset)
let region = CGRect(x: 0, y: 0, width: 360, height: 300)
let plateCrop = CGRect(x: 0, y: 0, width: 240, height: 160)
let authoredBox = CGRect(x: 18, y: 16, width: 48, height: 32)

struct DiffCount { var any = 0, over20 = 0, maxDelta = 0, area = 0 }

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func text(_ value: Any?) -> String { value as? String ?? "" }
func flag(_ value: Any?) -> Bool { (value as? NSNumber)?.boolValue ?? false }

func loadCG(_ url: URL) -> CGImage {
    let src = CGImageSourceCreateWithURL(url as CFURL, nil)!
    return CGImageSourceCreateImageAtIndex(src, 0, nil)!
}

func readPixels(_ image: CGImage, _ mode: ReaderMode) -> Bitmap {
    let width = image.width, height = image.height
    var pixels = [RGBA](repeating: RGBA(r: 0, g: 0, b: 0, a: 0), count: width * height)
    let context = CGContext(
        data: &pixels, width: width, height: height, bitsPerComponent: 8, bytesPerRow: width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    if mode == .yDown {
        context.translateBy(x: 0, y: CGFloat(height))
        context.scaleBy(x: 1, y: -1)
    }
    context.draw(image, in: CGRect(x: 0, y: 0, width: width, height: height))
    return Bitmap(width: width, height: height, pixels: pixels)
}

func bindReader(_ asset: CGImage) throws -> ReaderMode {
    let direct = readPixels(asset, .direct)
    if direct.at(0, 0)?.r == 255 && direct.at(0, 0)?.g == 0 && direct.at(0, 18)?.g == 170 && direct.at(26, 0)?.b == 255 {
        return .direct
    }
    let flipped = readPixels(asset, .yDown)
    if flipped.at(0, 0)?.r == 255 && flipped.at(0, 18)?.g == 170 && flipped.at(26, 0)?.b == 255 {
        return .yDown
    }
    throw CocoaError(.fileReadCorruptFile)
}

func loadPNG(_ url: URL) throws -> Bitmap { readPixels(loadCG(url), reader) }

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}

func nonblank(_ image: Bitmap) -> Int {
    image.pixels.reduce(0) { $0 + (($1.r < 250 || $1.g < 250 || $1.b < 250) ? 1 : 0) }
}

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
            let d = delta(a.pixels[a.atIndex(x, y)], b.pixels[b.atIndex(x, y)])
            if d > 0 { count.any += 1 }
            if d > 20 { count.over20 += 1 }
            if d > count.maxDelta { count.maxDelta = d }
        }
    }
    return count
}

extension Bitmap {
    func atIndex(_ x: Int, _ y: Int) -> Int { y * width + x }
}

func pack(_ count: DiffCount) -> [String: Any] {
    ["pixels": count.area, "deltaOver0": count.any, "deltaOver20": count.over20, "maxDelta": count.maxDelta]
}

struct Bounds { var count = 0, minX = 0, minY = 0, maxX = -1, maxY = -1
    var dict: [String: Any] {
        guard count > 0 else { return ["count": 0] }
        return ["count": count, "x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]
    }
}

func bounds(_ image: Bitmap, _ match: (RGBA) -> Bool) -> Bounds {
    var found = Bounds()
    for y in 0..<image.height {
        for x in 0..<image.width where match(image.pixels[image.atIndex(x, y)]) {
            if found.count == 0 { found.minX = x; found.minY = y; found.maxX = x; found.maxY = y }
            found.count += 1
            found.minX = min(found.minX, x); found.minY = min(found.minY, y)
            found.maxX = max(found.maxX, x); found.maxY = max(found.maxY, y)
        }
    }
    return found
}

func exactRed(_ p: RGBA) -> Bool { p.r == 255 && p.g == 0 && p.b == 0 }
func exactGreen(_ p: RGBA) -> Bool { p.r == 0 && p.g == 170 && p.b == 0 }
func exactBlue(_ p: RGBA) -> Bool { p.r == 0 && p.g == 0 && p.b == 255 }
func exactMagenta(_ p: RGBA) -> Bool { p.r == 255 && p.g == 0 && p.b == 255 }
func looseRed(_ p: RGBA) -> Bool { p.r > 200 && p.g < 40 && p.b < 40 }
func looseGreen(_ p: RGBA) -> Bool { p.g > 140 && p.r < 40 && p.b < 40 }

func orientation(_ red: Bounds, _ green: Bounds) -> String {
    if red.count == 0 || green.count == 0 { return "unseparated" }
    if red.minY < green.minY { return "upright" }
    if red.minY > green.minY { return "flipped" }
    return "same-row"
}

func sample(_ image: Bitmap, _ x: Int, _ y: Int) -> [Int] {
    guard let pixel = image.at(x, y) else { return [] }
    return [Int(pixel.r), Int(pixel.g), Int(pixel.b)]
}

func crop(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX.rounded())), y0 = max(0, Int(rect.minY.rounded()))
    let x1 = min(image.width, Int(rect.maxX.rounded())), y1 = min(image.height, Int(rect.maxY.rounded()))
    var pixels: [RGBA] = []
    if x1 <= x0 || y1 <= y0 { return Bitmap(width: 0, height: 0, pixels: []) }
    for y in y0..<y1 { for x in x0..<x1 { pixels.append(image.pixels[image.atIndex(x, y)]) } }
    return Bitmap(width: x1 - x0, height: y1 - y0, pixels: pixels)
}

func localCompare(_ reference: Bitmap, _ candidate: Bitmap, referenceRect: CGRect, candidateRect: CGRect) -> [String: Any] {
    let left = crop(reference, referenceRect)
    let right = crop(candidate, candidateRect)
    if left.width == 0 || right.width == 0 { return ["status": "empty"] }
    if left.width != right.width || left.height != right.height {
        return ["status": "size-differs", "reference": [left.width, left.height], "candidate": [right.width, right.height]]
    }
    var packed = pack(compare(left, right, bounds: nil))
    packed["status"] = "view-local"
    packed["note"] = "Crops of the SwiftUI box and the AppKit placed rect. Placement is not part of this number."
    return packed
}

func rectOf(_ value: [String: Any]) -> CGRect {
    CGRect(x: number(value["x"]!), y: number(value["y"]!), width: number(value["width"]!), height: number(value["height"]!))
}

func record(_ arm: String, _ width: Int, _ pass: String) -> [String: Any] {
    records.first { text($0["arm"]) == arm && Int(number($0["width"]!)) == width && text($0["pass"]) == pass }!
}

var rows: [[String: Any]] = []
var plateRows: [(String, String, Int, Bitmap, Bitmap, CGRect)] = []
let armOrder = records.filter { text($0["pass"]) == "a" && Int(number($0["width"]!)) == 390 }.map { text($0["arm"]) }

for arm in armOrder {
    for width in [390, 1440] {
        let leftRecord = record(arm, width, "a")
        let rightRecord = record(arm, width, "b")
        let referenceA = try loadPNG(source.appendingPathComponent(text(leftRecord["swiftuiFile"])))
        let referenceB = try loadPNG(source.appendingPathComponent(text(rightRecord["swiftuiFile"])))
        let candidateA = try loadPNG(source.appendingPathComponent(text(leftRecord["appkitFile"])))
        let candidateB = try loadPNG(source.appendingPathComponent(text(rightRecord["appkitFile"])))
        let placed = rectOf(dict(leftRecord["placedRect"]))
        let red = bounds(candidateA, exactRed)
        let green = bounds(candidateA, exactGreen)
        let blue = bounds(candidateA, exactBlue)
        let magenta = bounds(candidateA, exactMagenta)
        let looseR = bounds(candidateA, looseRed)
        let looseG = bounds(candidateA, looseGreen)
        let swiftRed = bounds(referenceA, exactRed)
        let swiftGreen = bounds(referenceA, exactGreen)
        let exactName = orientation(red, green)
        let name = exactName == "unseparated" ? orientation(looseR, looseG) : exactName
        let repeatReference = compare(referenceA, referenceB, bounds: nil)
        let repeatCandidate = compare(candidateA, candidateB, bounds: nil)
        let whole = compare(referenceA, candidateA, bounds: nil)
        let regionDiff = compare(referenceA, candidateA, bounds: region)
        let boxDiff = compare(referenceA, candidateA, bounds: authoredBox)
        var absolute: [[String: Any]] = []
        for point in [(18, 16), (19, 17), (44, 16), (18, 34), (44, 34), (26, 30), (26, 22), (18, 40), (57, 16)] {
            absolute.append([
                "at": [point.0, point.1],
                "swiftui": sample(referenceA, point.0, point.1),
                "appkit": sample(candidateA, point.0, point.1),
            ])
        }
        var corners: [[String: Any]] = []
        let cornerPoints = [(0, 0), (max(0, Int(placed.width) - 1), 0), (0, max(0, Int(placed.height) - 1)), (max(0, Int(placed.width) - 1), max(0, Int(placed.height) - 1))]
        for point in cornerPoints {
            let x = Int(placed.minX) + point.0
            let y = Int(placed.minY) + point.1
            corners.append(["local": [point.0, point.1], "at": [x, y], "appkit": sample(candidateA, x, y), "swiftuiBox": sample(referenceA, Int(authoredBox.minX) + point.0, Int(authoredBox.minY) + point.1)])
        }
        let kind = text(leftRecord["kind"])
        let verdict: String
        if kind != "nsimageview" {
            verdict = "control"
        } else if whole.over20 <= repeatReference.over20 {
            verdict = "measured-match"
        } else {
            verdict = "measured-mismatch"
        }
        rows.append([
            "arm": arm,
            "label": text(leftRecord["label"]),
            "kind": kind,
            "width": width,
            "height": Int(number(leftRecord["height"]!)),
            "sourceFit": text(leftRecord["sourceFit"]),
            "planFit": text(leftRecord["planFit"]),
            "planFitSource": text(leftRecord["planFitSource"]),
            "hostFlipped": flag(leftRecord["hostFlipped"]),
            "capture": text(leftRecord["capture"]),
            "representation": text(leftRecord["representation"]),
            "wrongVerticalFlip": flag(leftRecord["wrongVerticalFlip"]),
            "verdict": verdict,
            "orientation": name,
            "orientationBasis": exactName == "unseparated" ? "loose" : "exact",
            "swiftuiOrientation": orientation(swiftRed, swiftGreen),
            "nonblank": ["swiftuiA": nonblank(referenceA), "swiftuiB": nonblank(referenceB), "appkitA": nonblank(candidateA), "appkitB": nonblank(candidateB)],
            "referenceRepeat": pack(repeatReference),
            "appkitRepeat": pack(repeatCandidate),
            "againstSwiftUI": ["whole": pack(whole), "region360x300": pack(regionDiff), "authoredBox": pack(boxDiff)],
            "viewLocal": localCompare(referenceA, candidateA, referenceRect: authoredBox, candidateRect: placed),
            "placedRect": dict(leftRecord["placedRect"]),
            "red": ["exact": red.dict, "loose": looseR.dict],
            "green": ["exact": green.dict, "loose": looseG.dict],
            "blue": blue.dict,
            "magenta": magenta.dict,
            "swiftuiRed": swiftRed.dict,
            "swiftuiGreen": swiftGreen.dict,
            "samples": absolute,
            "corners": corners,
            "swiftuiSha256": text(leftRecord["swiftuiSha256"]),
            "appkitSha256": text(leftRecord["appkitSha256"]),
            "swiftuiMatchesAuthoredFit": flag(leftRecord["swiftuiMatchesAuthoredFit"]),
        ])
        plateRows.append((arm, text(leftRecord["label"]), width, referenceA, candidateA, placed))
    }
}

func rowMap(_ arm: String, _ width: Int) -> [String: Any] {
    rows.first { text($0["arm"]) == arm && ($0["width"] as? Int) == width }!
}

func sharedOrientation(_ arm: String) -> String {
    let left = text(rowMap(arm, 390)["orientation"])
    let right = text(rowMap(arm, 1440)["orientation"])
    return left == right ? left : "widths-disagree \(left)/\(right)"
}

func shown(_ value: Any?) -> String {
    guard let value else { return "absent" }
    if let text = value as? String { return text }
    if let number = value as? NSNumber { return number.stringValue }
    return String(describing: value)
}

func redY(_ arm: String, _ width: Int, _ key: String) -> String {
    let color = dict(rowMap(arm, width)[key])
    let exact = color["y"] != nil ? color : dict(color["exact"])
    return shown(exact["y"])
}

func sha(_ arm: String, _ width: Int) -> String { text(rowMap(arm, width)["appkitSha256"]) }

var findings: [String] = []
var unresolved: [String] = []
let focus = dict(host["focus"])
if flag(focus["windowVisible"]) { unresolved.append("A cache window became visible.") }
if flag(focus["windowKey"]) { unresolved.append("A cache window became key.") }
if flag(focus["activationChanged"]) { unresolved.append("App activation changed during capture.") }
if flag(focus["windowStopped"]) { unresolved.append("Window fallback stopped after a visibility, key, or activation change.") }
let recordedReader = text(host["pixelReader"])
let usedReader = reader == .direct ? "direct" : "yDown"
if recordedReader != usedReader { unresolved.append("Pixel reader \(usedReader) does not match the probe record \(recordedReader).") }

let swiftNone = sharedOrientation("traversal-flipped-cgimage-none") == "" ? "" : text(rowMap("traversal-flipped-cgimage-none", 390)["swiftuiOrientation"])
let swiftNoneWide = text(rowMap("traversal-flipped-cgimage-none", 1440)["swiftuiOrientation"])
if swiftNone != swiftNoneWide { unresolved.append("SwiftUI orientation disagrees across widths.") }
let trav = sharedOrientation("traversal-flipped-cgimage-none")
let cache = sharedOrientation("cache-flipped-cgimage-none")
let fileTrav = sharedOrientation("traversal-flipped-file-none")
let fileCache = sharedOrientation("cache-flipped-file-none")
let bitmapTrav = sharedOrientation("traversal-flipped-bitmap-none")
let bitmapCache = sharedOrientation("cache-flipped-bitmap-none")
let fillTrav = sharedOrientation("traversal-flipped-cgimage-fill")
let fillCache = sharedOrientation("cache-flipped-cgimage-fill")
let wrongCache = sharedOrientation("wrongflip-cache-flipped-cgimage-none")
let wrongTrav = sharedOrientation("wrongflip-traversal-flipped-cgimage-none")
let hostOffTrav = sharedOrientation("traversal-unflipped-cgimage-none")
let hostOffCache = sharedOrientation("cache-unflipped-cgimage-none")
let colorFlip = sharedOrientation("color-flipped-traversal")
let colorUnflip = sharedOrientation("color-unflipped-traversal")
let colorCache = sharedOrientation("color-unflipped-cache")
let cgDraw = sharedOrientation("cgimage-draw-traversal")
let cgWrong = sharedOrientation("cgimage-draw-wrongflip-traversal")

findings.append("SwiftUI none is \(swiftNone) at both widths. Red origin y is \(redY("traversal-flipped-cgimage-none", 390, "swiftuiRed")) at 390 and \(redY("traversal-flipped-cgimage-none", 1440, "swiftuiRed")) at 1440.")
findings.append("Traversal NSImageView none, cgImage representation, flipped host: \(trav). Red origin y is \(redY("traversal-flipped-cgimage-none", 390, "red")) at 390 and \(redY("traversal-flipped-cgimage-none", 1440, "red")) at 1440.")
findings.append("cacheDisplay of that same NSImageView: \(cache). Capture path 390 is \(text(rowMap("cache-flipped-cgimage-none", 390)["capture"])).")
if trav == "flipped" && cache == "upright" {
    findings.append("The custom CGContext traversal flips the NSImageView and cacheDisplay does not. The offscreen traversal is sufficient for the y offset.")
} else if trav == "flipped" && cache == "flipped" {
    findings.append("The NSImageView stays flipped under cacheDisplay. The custom traversal is not required to produce the flip.")
} else if trav.hasPrefix("widths-disagree") || cache.hasPrefix("widths-disagree") || cache == "unseparated" || trav == "unseparated" {
    unresolved.append("Traversal versus cacheDisplay orientation is \(trav) / \(cache).")
}

let assetProps = dict(host["assetProperties"])
findings.append("Source PNG orientation property is \(shown(assetProps["orientation"])). TIFF orientation is \(shown(assetProps["tiffOrientation"])).")
if [trav, fileTrav, bitmapTrav].allSatisfy({ $0 == trav }) && [cache, fileCache, bitmapCache].allSatisfy({ $0 == cache }) {
    findings.append("NSImage(cgImage:size:), NSImage(contentsOf:), and NSBitmapImageRep(cgImage:) share one orientation on the traversal (\(trav)) and one on cacheDisplay (\(cache)). Representation construction does not move the red mark.")
} else {
    findings.append("Representation orientations differ. Traversal cgImage/file/bitmap \(trav)/\(fileTrav)/\(bitmapTrav). Cache \(cache)/\(fileCache)/\(bitmapCache).")
    unresolved.append("Image representation results are not uniform.")
}
if fillTrav == trav && fillCache == cache {
    findings.append("plan.fields.fit fill has the same vertical order as none on each capture path (\(fillTrav) traversal, \(fillCache) cache). Fit changes scale, not the flip.")
} else {
    findings.append("Fit none and fill disagree. Traversal \(trav) versus \(fillTrav). Cache \(cache) versus \(fillCache).")
}
let planFillSameSwift = flag(rowMap("plan-fill-source-none", 390)["swiftuiMatchesAuthoredFit"]) && flag(rowMap("plan-fill-source-none", 1440)["swiftuiMatchesAuthoredFit"])
let planNoneSameSwift = flag(rowMap("plan-none-source-fill", 390)["swiftuiMatchesAuthoredFit"]) && flag(rowMap("plan-none-source-fill", 1440)["swiftuiMatchesAuthoredFit"])
let planFillMatchesFill = sha("plan-fill-source-none", 390) == sha("traversal-flipped-cgimage-fill", 390) && sha("plan-fill-source-none", 1440) == sha("traversal-flipped-cgimage-fill", 1440)
let planNoneMatchesNone = sha("plan-none-source-fill", 390) == sha("traversal-flipped-cgimage-none", 390) && sha("plan-none-source-fill", 1440) == sha("traversal-flipped-cgimage-none", 1440)
let planFillDiffersFromNone = sha("plan-fill-source-none", 390) != sha("traversal-flipped-cgimage-none", 390)
findings.append("Plan-only fit fill, source fit none: SwiftUI stayed on the none render \(planFillSameSwift). AppKit matched the authored fill traversal \(planFillMatchesFill) and differed from none \(planFillDiffersFromNone).")
findings.append("Plan-only fit none, source fit fill: SwiftUI stayed on the fill render \(planNoneSameSwift). AppKit matched the authored none traversal \(planNoneMatchesNone).")
if !planFillSameSwift || !planNoneSameSwift { unresolved.append("A plan-only fit switch changed the SwiftUI oracle.") }

if cache == "upright" && wrongCache == "flipped" {
    findings.append("The extra vertical flip on the upright cacheDisplay NSImageView reverses it. Flipping every image draw would break this already upright capture.")
} else if cache == "upright" && wrongCache == "upright" {
    unresolved.append("The indiscriminate flip control did not change the upright cacheDisplay orientation.")
} else {
    findings.append("Wrong-flip cache control is \(wrongCache) against cache \(cache). Wrong-flip traversal is \(wrongTrav) against traversal \(trav).")
}
if cgDraw == "upright" && cgWrong == "flipped" {
    findings.append("CGContext.draw of the upright asset is upright in the traversal, and the same draw with an extra flip is flipped.")
}
findings.append("Unflipped color view in the traversal is \(colorUnflip). The same view under cacheDisplay is \(colorCache). Flipped color view in the traversal is \(colorFlip).")
if colorUnflip == "flipped" && colorCache == "upright" {
    findings.append("The traversal mirrors an unflipped NSView whose top is red. cacheDisplay keeps that view upright. The mirror is the traversal's flipped flag on an unflipped view, not a stored image orientation.")
} else if colorUnflip == "upright" && trav == "flipped" {
    findings.append("The unflipped color view stays upright in the traversal while NSImageView flips. The image draw, not every unflipped view, is flipped.")
}
findings.append("Unflipped host, same NSImageView: traversal \(hostOffTrav), cacheDisplay \(hostOffCache). Whole-frame placement follows the host coordinate system.")
findings.append("CGImage draw through the traversal, not an NSImageView: \(cgDraw).")

for row in rows {
    let repeatOver = (dict(row["appkitRepeat"])["deltaOver20"] as? Int) ?? 0
    let referenceOver = (dict(row["referenceRepeat"])["deltaOver20"] as? Int) ?? 0
    let widthText = shown(row["width"])
    if repeatOver > 0 { unresolved.append("\(text(row["arm"])) \(widthText) AppKit repeat deltaOver20 \(repeatOver).") }
    if referenceOver > 0 { unresolved.append("\(text(row["arm"])) \(widthText) SwiftUI repeat deltaOver20 \(referenceOver).") }
    if (dict(row["nonblank"])["appkitA"] as? Int) == 0 { unresolved.append("\(text(row["arm"])) \(widthText) AppKit frame is blank.") }
    if text(row["orientation"]) == "unseparated" { unresolved.append("\(text(row["arm"])) \(widthText) red and green were not both found.") }
}

let seen = NSMutableOrderedSet()
var uniqueUnresolved: [String] = []
for item in unresolved where !seen.contains(item) {
    seen.add(item)
    uniqueUnresolved.append(item)
}

func writePlate(_ name: String, _ width: Int, _ mode: String) throws {
    let group = plateRows.filter { $0.2 == width }
    let scale = mode == "view" ? 4 : 1
    let cellW = mode == "view" ? 48 * scale : Int(plateCrop.width)
    let cellH = mode == "view" ? 32 * scale : Int(plateCrop.height)
    let label = 18
    let columns = 3
    let plateW = columns * cellW
    let plateH = group.count * (cellH + label)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    func blit(_ image: Bitmap, _ originX: Int, _ originY: Int) {
        for y in 0..<image.height {
            for x in 0..<image.width {
                let pixel = image.pixels[image.atIndex(x, y)]
                if scale == 1 {
                    put(originX + x, originY + y, pixel)
                } else {
                    for dy in 0..<scale {
                        for dx in 0..<scale { put(originX + x * scale + dx, originY + y * scale + dy, pixel) }
                    }
                }
            }
        }
    }
    for (index, row) in group.enumerated() {
        let top = index * (cellH + label) + label
        let left: Bitmap
        let right: Bitmap
        if mode == "view" {
            left = crop(row.3, authoredBox)
            right = crop(row.4, row.5)
        } else {
            left = crop(row.3, plateCrop)
            right = crop(row.4, plateCrop)
        }
        blit(left, 0, top)
        blit(right, cellW, top)
        if left.width == right.width && left.height == right.height && left.width > 0 {
            for y in 0..<left.height {
                for x in 0..<left.width {
                    let d = delta(left.pixels[left.atIndex(x, y)], right.pixels[right.atIndex(x, y)])
                    let pixel = d > 20 ? RGBA(r: 196, g: 32, b: 42, a: 255) : d > 0 ? RGBA(r: 176, g: 176, b: 255, a: 255) : RGBA(r: 255, g: 255, b: 255, a: 255)
                    if scale == 1 {
                        put(2 * cellW + x, top + y, pixel)
                    } else {
                        for dy in 0..<scale {
                            for dx in 0..<scale { put(2 * cellW + x * scale + dx, top + y * scale + dy, pixel) }
                        }
                    }
                }
            }
        }
    }
    let context = CGContext(data: &pixels, width: plateW, height: plateH, bitsPerComponent: 8, bytesPerRow: plateW * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(plateH))
    context.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    let attributes: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 11), .foregroundColor: NSColor.black]
    for (index, row) in group.enumerated() {
        let y = CGFloat(index * (cellH + label))
        for (column, title) in [row.1, "AppKit", mode == "view" ? "view delta" : "delta"].enumerated() {
            (title as NSString).draw(in: CGRect(x: column * cellW + 4, y: Int(y), width: cellW - 8, height: label), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent(name)
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

try writePlate("plate-frame-390.png", 390, "frame")
try writePlate("plate-frame-1440.png", 1440, "frame")
try writePlate("plate-view-390.png", 390, "view")
try writePlate("plate-view-1440.png", 1440, "view")

let results: [String: Any] = [
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": plan["mismatch"] as Any,
        "nonblank": plan["nonblank"] as Any,
        "upright": "exact red minY is above exact green minY",
        "flipped": "exact red minY is below exact green minY",
        "viewLocal": "diagnostic crop of the placed view against the SwiftUI box; not a whole-frame pass and not a corrected replay",
        "control": "color and CGImage draws are not NSImageView results",
        "whole": "full viewport",
        "region360x300": "top-left crop shared with the matrix scorer",
        "authoredBox": "48x32 rect at (18, 16)",
    ],
    "pixelReader": usedReader,
    "composite": host["composite"] as Any,
    "focus": focus,
    "findings": findings,
    "unresolved": uniqueUnresolved,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
print(findings.joined(separator: "\n"))
print("unresolved \(uniqueUnresolved.count)")
