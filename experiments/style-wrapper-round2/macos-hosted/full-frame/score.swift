import AppKit
import CryptoKit
import Foundation
import UniformTypeIdentifiers

// Full-frame scores for the frozen hosted-macOS PNGs.
// Reads experiments/style-wrapper-round2/macos-hosted/evidence and writes only to the output directory.
// Does not open a window, boot a simulator, or recapture.

struct RGBA { var r, g, b, a: UInt8 }
struct Bitmap {
    var width, height: Int
    var pixels: [RGBA]
    func index(_ x: Int, _ y: Int) -> Int { y * width + x }
    func at(_ x: Int, _ y: Int) -> RGBA? {
        guard x >= 0, y >= 0, x < width, y < height else { return nil }
        return pixels[index(x, y)]
    }
}
struct RepInfo {
    var pixelsWide, pixelsHigh, bitsPerPixel, samplesPerPixel: Int
    var colorSpace: String
}
struct Loaded {
    var image: Bitmap
    var orientation, hash, name, renderHash: String
    var info: RepInfo
    var renderPixelsWide, renderPixelsHigh: Int
}
struct Stats {
    var pixels = 0, deltaOver0 = 0, deltaOver20 = 0, maxDelta = 0
    var nonblankReference = 0, nonblankCandidate = 0
}
struct Bucket: Hashable { var ar, ag, ab, br, bg, bb: UInt8 }
struct Frame { var name: String; var logical: CGRect }
struct Analysis {
    var full, crop, residual: Stats
    var minX, minY, maxX, maxY: Int
    var cropX, cropY, beside: Int
    var example: (Int, Int, RGBA, RGBA, Int)?
    var buckets: [Bucket: Int]
    var align: [String: Int]
    var cell: [RGBA]
    var cellW, cellH, factor: Int
    var cellCrop: CGRect
    var hasResidual: Bool { residual.deltaOver20 > 0 }
}

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score EVIDENCE_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
if source.standardizedFileURL == output.standardizedFileURL || output.lastPathComponent != "full-frame" {
    fputs("refusing to write outside macos-hosted/full-frame\n", stderr)
    exit(2)
}

func number(_ value: Any?) -> Double {
    if let value = value as? NSNumber { return value.doubleValue }
    return 0
}
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }
func ints(_ value: Any?) -> [Int] { list(value).map { Int(number($0)) } }
func jsonNumber(_ value: Double) -> Any {
    if value.isFinite, value == value.rounded(), abs(value) < Double(Int.max) { return Int(value) }
    return (value * 10000).rounded() / 10000
}
func share(_ part: Int, _ whole: Int) -> Double {
    guard whole > 0 else { return 0 }
    return (Double(part) / Double(whole) * 10000).rounded() / 10000
}
func field(_ body: String, _ key: String) -> String {
    for line in body.split(separator: "\n") {
        let row = String(line)
        if row.hasPrefix(key + "=") { return String(row.dropFirst(key.count + 1)) }
    }
    return ""
}

func colorName(_ rep: NSBitmapImageRep) -> String {
    if let name = rep.colorSpace.cgColorSpace?.name { return name as String }
    return "unknown"
}

func loadRep(_ url: URL) throws -> (Bitmap, RepInfo, String) {
    let data = try Data(contentsOf: url)
    let hash = SHA256.hash(data: data).map { String(format: "%02x", $0) }.joined()
    let loaded: (Bitmap, RepInfo) = try autoreleasepool {
        guard let rep = NSBitmapImageRep(data: data), let raw = rep.bitmapData else { throw CocoaError(.fileReadCorruptFile) }
        let width = rep.pixelsWide, height = rep.pixelsHigh
        let bpp = max(1, rep.bitsPerPixel / 8)
        var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: width * height)
        for y in 0..<height {
            for x in 0..<width {
                let i = y * rep.bytesPerRow + x * bpp
                let r = Int(raw[i])
                let g = bpp > 1 ? Int(raw[i + 1]) : r
                let b = bpp > 2 ? Int(raw[i + 2]) : r
                let a = bpp > 3 ? Int(raw[i + 3]) : 255
                pixels[y * width + x] = RGBA(
                    r: UInt8((r * a + 255 * (255 - a)) / 255),
                    g: UInt8((g * a + 255 * (255 - a)) / 255),
                    b: UInt8((b * a + 255 * (255 - a)) / 255),
                    a: 255
                )
            }
        }
        let info = RepInfo(pixelsWide: width, pixelsHigh: height, bitsPerPixel: rep.bitsPerPixel, samplesPerPixel: rep.samplesPerPixel, colorSpace: colorName(rep))
        return (Bitmap(width: width, height: height, pixels: pixels), info)
    }
    return (loaded.0, loaded.1, hash)
}

func flip(_ image: Bitmap) -> Bitmap {
    var pixels = [RGBA](repeating: RGBA(r: 0, g: 0, b: 0, a: 255), count: image.pixels.count)
    for y in 0..<image.height {
        for x in 0..<image.width {
            pixels[(image.height - 1 - y) * image.width + x] = image.pixels[image.index(x, y)]
        }
    }
    return Bitmap(width: image.width, height: image.height, pixels: pixels)
}

func matches(_ image: Bitmap, _ anchor: [String: Any]) -> Bool {
    let x = Int(number(anchor["x"])), y = Int(number(anchor["y"]))
    let expected = ints(anchor["rgb"])
    guard expected.count >= 3, let pixel = image.at(x, y) else { return false }
    return abs(Int(pixel.r) - expected[0]) <= 2 && abs(Int(pixel.g) - expected[1]) <= 2 && abs(Int(pixel.b) - expected[2]) <= 2
}

func orient(_ image: Bitmap, _ anchor: [String: Any]) -> (Bitmap, String) {
    if matches(image, anchor) { return (image, "png-row-0") }
    let flipped = flip(image)
    if matches(flipped, anchor) { return (flipped, "flipped-to-match-probe-anchor") }
    return (image, "anchor-mismatch")
}

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}
func ink(_ pixel: RGBA) -> Bool { pixel.r < 250 || pixel.g < 250 || pixel.b < 250 }
func rgb(_ pixel: RGBA) -> [Int] { [Int(pixel.r), Int(pixel.g), Int(pixel.b)] }

func pack(_ count: Stats) -> [String: Any] {
    ["pixels": count.pixels, "deltaOver0": count.deltaOver0, "deltaOver20": count.deltaOver20, "maxDelta": count.maxDelta, "nonblankReference": count.nonblankReference, "nonblankCandidate": count.nonblankCandidate]
}

func rectJSON(_ rect: CGRect) -> [String: Any] {
    ["x": jsonNumber(rect.minX), "y": jsonNumber(rect.minY), "width": jsonNumber(rect.width), "height": jsonNumber(rect.height)]
}

func record(_ meaning: String, _ id: String, _ width: Int, _ pass: String, _ pool: [[String: Any]]) -> [String: Any]? {
    pool.first { text($0["meaning"]) == meaning && text($0["id"]) == id && Int(number($0["width"])) == width && text($0["pass"]) == pass }
}

func positiveID(_ meaning: String) -> String { meaning == "navigation.destination" ? "detail" : "positive" }
func negativeID(_ meaning: String) -> String {
    switch meaning {
    case "control.edit", "control.action": return "disabled"
    case "list.items": return "reversed-keys"
    case "scroll.axis": return "zero-offset"
    case "navigation.destination": return "other"
    default: return ""
    }
}

func logicalFrames(_ item: [String: Any]) -> [Frame] {
    let fixed = dict(item["fixed"])
    var frames: [Frame] = []
    if fixed["frame"] != nil {
        let frame = dict(fixed["frame"])
        frames.append(Frame(name: "frame", logical: CGRect(x: number(frame["x"]), y: number(frame["y"]), width: number(frame["width"]), height: number(frame["height"]))))
    }
    if fixed["swatch"] != nil {
        let swatch = dict(fixed["swatch"])
        if swatch["x"] != nil {
            frames.append(Frame(name: "swatch", logical: CGRect(x: number(swatch["x"]), y: number(swatch["y"]), width: number(swatch["width"]), height: number(swatch["height"]))))
        }
    }
    if fixed["split"] != nil {
        let split = dict(fixed["split"])
        let x = number(split["x"]), y = number(split["y"])
        let sidebar = number(split["sidebar"]), detail = number(split["detail"]), height = number(split["height"])
        frames.append(Frame(name: "sidebar", logical: CGRect(x: x, y: y, width: sidebar, height: height)))
        frames.append(Frame(name: "detail", logical: CGRect(x: x + sidebar, y: y, width: detail, height: height)))
        frames.append(Frame(name: "split", logical: CGRect(x: x, y: y, width: sidebar + detail, height: height)))
    }
    return frames
}

func scaleRect(_ rect: CGRect, _ scale: Double) -> CGRect {
    CGRect(x: rect.minX * scale, y: rect.minY * scale, width: rect.width * scale, height: rect.height * scale)
}

func regionInk(_ image: Bitmap, _ rect: CGRect) -> (pixels: Int, nonblank: Int) {
    let limit = CGRect(x: 0, y: 0, width: image.width, height: image.height).intersection(rect)
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    var count = 0
    guard x1 > x0, y1 > y0 else { return (0, 0) }
    for y in y0..<y1 {
        for x in x0..<x1 where ink(image.pixels[image.index(x, y)]) { count += 1 }
    }
    return ((x1 - x0) * (y1 - y0), count)
}

func plateFactor(_ wide: Int, _ high: Int, _ logicalWidth: Int) -> Int {
    let preferred = logicalWidth >= 1000 ? 8 : 4
    if wide % preferred == 0 && high % preferred == 0 { return preferred }
    for candidate in [8, 4, 2, 1] where wide % candidate == 0 && high % candidate == 0 { return candidate }
    return 1
}

func analyze(_ left: Bitmap, _ right: Bitmap, _ crop: CGRect, _ frames: [Frame], _ scale: Double, _ factor: Int, _ makeCell: Bool) -> Analysis {
    var full = Stats(), cropStats = Stats(), residual = Stats()
    var minX = Int.max, minY = Int.max, maxX = -1, maxY = -1
    var cropX = 0, cropY = 0, beside = 0
    var example: (Int, Int, RGBA, RGBA, Int)?
    var buckets: [Bucket: Int] = [:]
    var align = [String: Int]()
    let same = left.width == right.width && left.height == right.height
    let width = min(left.width, right.width), height = min(left.height, right.height)
    let limit = CGRect(x: 0, y: 0, width: width, height: height).intersection(crop)
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    let cellW = makeCell ? width / factor : 0
    let cellH = makeCell ? height / factor : 0
    var cell = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: max(0, cellW * cellH))
    let red = RGBA(r: 196, g: 32, b: 42, a: 255)
    let blue = RGBA(r: 176, g: 176, b: 255, a: 255)
    if !same {
        let area = width * height
        full = Stats(pixels: area, deltaOver0: area, deltaOver20: area, maxDelta: 255, nonblankReference: 0, nonblankCandidate: 0)
        return Analysis(full: full, crop: full, residual: Stats(), minX: 0, minY: 0, maxX: -1, maxY: -1, cropX: 0, cropY: 0, beside: 0, example: nil, buckets: [:], align: [:], cell: cell, cellW: cellW, cellH: cellH, factor: factor, cellCrop: .zero)
    }
    let scaled = frames.map { ($0.name, scaleRect($0.logical, scale)) }
    for y in 0..<height {
        for x in 0..<width {
            let a = left.pixels[left.index(x, y)]
            let b = right.pixels[right.index(x, y)]
            let d = delta(a, b)
            let inX = x >= x0 && x < x1
            let inY = y >= y0 && y < y1
            let inCrop = inX && inY
            func add(_ stats: inout Stats) {
                stats.pixels += 1
                if ink(a) { stats.nonblankReference += 1 }
                if ink(b) { stats.nonblankCandidate += 1 }
                if d > 0 { stats.deltaOver0 += 1 }
                if d > 20 { stats.deltaOver20 += 1 }
                if d > stats.maxDelta { stats.maxDelta = d }
            }
            add(&full)
            if inCrop { add(&cropStats) } else { add(&residual) }
            if makeCell {
                let i = (y / factor) * cellW + (x / factor)
                if d > 20 { cell[i] = red }
                else if d > 0 && cell[i].r == 255 && cell[i].g == 255 && cell[i].b == 255 { cell[i] = blue }
            }
            if !inCrop && d > 20 {
                if x < minX { minX = x }
                if y < minY { minY = y }
                if x > maxX { maxX = x }
                if y > maxY { maxY = y }
                if inX { cropX += 1 }
                else if inY { cropY += 1 }
                else { beside += 1 }
                if example == nil { example = (x, y, a, b, d) }
                let key = Bucket(ar: a.r / 16, ag: a.g / 16, ab: a.b / 16, br: b.r / 16, bg: b.g / 16, bb: b.b / 16)
                buckets[key, default: 0] += 1
                for (name, rect) in scaled where x >= Int(rect.minX) && x < Int(rect.maxX) { align[name, default: 0] += 1 }
            }
        }
    }
    let cellCrop = CGRect(x: Double(x0) / Double(factor), y: Double(y0) / Double(factor), width: Double(x1 - x0) / Double(factor), height: Double(y1 - y0) / Double(factor))
    return Analysis(full: full, crop: cropStats, residual: residual, minX: minX, minY: minY, maxX: maxX, maxY: maxY, cropX: cropX, cropY: cropY, beside: beside, example: example, buckets: buckets, align: align, cell: cell, cellW: cellW, cellH: cellH, factor: factor, cellCrop: cellCrop)
}

func boundsJSON(_ analysis: Analysis, _ scale: Double) -> Any {
    guard analysis.hasResidual else { return NSNull() }
    let width = analysis.maxX - analysis.minX + 1
    let height = analysis.maxY - analysis.minY + 1
    return [
        "pixels": ["x": analysis.minX, "y": analysis.minY, "width": width, "height": height],
        "logical": ["x": jsonNumber(Double(analysis.minX) / scale), "y": jsonNumber(Double(analysis.minY) / scale), "width": jsonNumber(Double(width) / scale), "height": jsonNumber(Double(height) / scale)],
    ]
}

func sampleJSON(_ sample: (Int, Int, RGBA, RGBA, Int)?) -> Any {
    guard let sample else { return NSNull() }
    return ["x": sample.0, "y": sample.1, "reference": rgb(sample.2), "candidate": rgb(sample.3), "delta": sample.4]
}

func bucketJSON(_ analysis: Analysis) -> [[String: Any]] {
    analysis.buckets.sorted {
        if $0.value != $1.value { return $0.value > $1.value }
        let l = $0.key, r = $1.key
        return (l.ar, l.ag, l.ab, l.br, l.bg, l.bb) < (r.ar, r.ag, r.ab, r.br, r.bg, r.bb)
    }.prefix(3).map { entry in
        let key = entry.key
        return [
            "referenceFloor": [Int(key.ar) * 16, Int(key.ag) * 16, Int(key.ab) * 16],
            "candidateFloor": [Int(key.br) * 16, Int(key.bg) * 16, Int(key.bb) * 16],
            "pixels": entry.value,
            "share": share(entry.value, analysis.residual.deltaOver20),
        ]
    }
}

func paper(_ values: [Int]) -> Bool { values.count == 3 && values.allSatisfy { $0 >= 240 } }

func describe(_ meaning: String, _ analysis: Analysis, _ frames: [Frame], _ crop: CGRect, _ scale: Double) -> [String: Any] {
    let outside = analysis.residual.deltaOver20
    let inside = analysis.crop.deltaOver20
    if outside == 0 {
        return [
            "dominates": false,
            "status": "none",
            "observed": "No pixel outside the crop has a channel delta above 20. Full-frame deltaOver20 equals the crop.",
            "unknown": NSNull(),
        ]
    }
    let dominates = outside > inside
    let place: String
    let placeClear: Bool
    if share(analysis.cropX, outside) >= 0.85 {
        place = "\(analysis.cropX) of them continue past the crop inside its x range."
        placeClear = true
    } else if share(analysis.cropY, outside) >= 0.85 {
        place = "\(analysis.cropY) of them sit beside the crop inside its y range."
        placeClear = true
    } else if share(analysis.beside, outside) >= 0.85 {
        place = "\(analysis.beside) of them sit beyond both the crop's x range and its y range."
        placeClear = true
    } else {
        place = "They split across the crop's x range (\(analysis.cropX)), its y range (\(analysis.cropY)), and the far region (\(analysis.beside))."
        placeClear = false
    }
    let top = bucketJSON(analysis).first
    let colorClear = (top?["share"] as? Double ?? 0) >= 0.85
    var color = "The channel pairs are mixed."
    if let top, colorClear {
        let ref = top["referenceFloor"] as? [Int] ?? []
        let cand = top["candidateFloor"] as? [Int] ?? []
        color = "The common 16-level pair is source floor \(ref) and candidate floor \(cand), \(top["pixels"] ?? 0) pixels."
        if paper(ref) && !paper(cand) { color += " The source bin is near the white flatten and the candidate bin is painted." }
        else if paper(cand) && !paper(ref) { color += " The candidate bin is near the white flatten and the source bin is painted." }
        else if !paper(ref) && !paper(cand) { color += " Both bins are painted." }
    }
    let boxW = analysis.maxX - analysis.minX + 1
    let boxH = analysis.maxY - analysis.minY + 1
    let density = share(outside, boxW * boxH)
    let contained = frames.allSatisfy { crop.contains($0.logical) }
    var alignment = "No declared frame's x range holds 85% of these pixels."
    var aligned = false
    let ranked = frames.map { frame -> (Frame, Int) in
        (frame, analysis.align[frame.name] ?? 0)
    }.sorted { share($0.1, outside) == share($1.1, outside) ? $0.0.logical.width < $1.0.logical.width : share($0.1, outside) > share($1.1, outside) }
    if let best = ranked.first, share(best.1, outside) >= 0.85 {
        aligned = true
        let origin = Int(best.0.logical.minX), extent = Int(best.0.logical.maxX)
        alignment = "\(best.1) of them fall in the x range of declared \(best.0.name) (\(origin) to \(extent) pt)."
    }
    let bounds = "Bounds are pixels x \(analysis.minX)...\(analysis.maxX), y \(analysis.minY)...\(analysis.maxY) (logical x \(jsonNumber(Double(analysis.minX) / scale))...\(jsonNumber(Double(analysis.maxX) / scale)), y \(jsonNumber(Double(analysis.minY) / scale))...\(jsonNumber(Double(analysis.maxY) / scale))). Density inside that box is \(density)."
    let lead = dominates
        ? "Pixels outside the crop dominate \(meaning): \(outside) differ by more than 20, against \(inside) inside the crop."
        : "Pixels outside the crop do not dominate \(meaning): \(outside) differ by more than 20, against \(inside) inside the crop."
    let frameNote = contained ? "Every declared frame is inside the crop." : "A declared frame extends outside the crop."
    let observed = [lead, bounds, place, color, alignment, frameNote].joined(separator: " ")
    let unknown: Any = (placeClear || colorClear || aligned)
        ? "No subview bounds were stored for the area outside the crop, so the drawing object is not identified."
        : "The place, colors, and declared frames do not identify a cause."
    return ["dominates": dominates, "status": (placeClear || colorClear || aligned) ? "observed" : "unknown", "observed": observed, "unknown": unknown]
}

func stroke(_ pixels: inout [RGBA], _ width: Int, _ height: Int, _ rect: CGRect, _ color: RGBA) {
    guard width > 1, height > 1 else { return }
    var box = rect
    if box.width < 2 { box.size.width = 2 }
    if box.height < 2 { box.size.height = 2 }
    let x0 = min(width - 2, max(0, Int(box.minX.rounded(.down))))
    let y0 = min(height - 2, max(0, Int(box.minY.rounded(.down))))
    let x1 = min(width - 1, max(x0 + 1, Int(box.maxX.rounded(.up)) - 1))
    let y1 = min(height - 1, max(y0 + 1, Int(box.maxY.rounded(.up)) - 1))
    for x in x0...x1 {
        pixels[y0 * width + x] = color
        pixels[(y0 + 1) * width + x] = color
        pixels[y1 * width + x] = color
        pixels[(y1 - 1) * width + x] = color
    }
    for y in y0...y1 {
        pixels[y * width + x0] = color
        pixels[y * width + (x0 + 1)] = color
        pixels[y * width + x1] = color
        pixels[y * width + (x1 - 1)] = color
    }
}

func fileJSON(_ loaded: Loaded) -> [String: Any] {
    [
        "name": loaded.name,
        "sha256": loaded.hash,
        "pixelsWide": loaded.info.pixelsWide,
        "pixelsHigh": loaded.info.pixelsHigh,
        "bitsPerPixel": loaded.info.bitsPerPixel,
        "samplesPerPixel": loaded.info.samplesPerPixel,
        "colorSpace": loaded.info.colorSpace,
        "orientation": loaded.orientation,
        "sha256MatchesRender": loaded.hash == loaded.renderHash || loaded.hash == loaded.renderHash.lowercased(),
        "renderSha256": loaded.renderHash,
        "pixelsWideMatchesRender": loaded.info.pixelsWide == loaded.renderPixelsWide,
        "pixelsHighMatchesRender": loaded.info.pixelsHigh == loaded.renderPixelsHigh,
    ]
}

func loadEngine(_ row: [String: Any], _ engine: String) throws -> Loaded {
    let body = dict(row[engine])
    let surface = dict(body["surface"])
    let name = text(body["file"])
    let (raw, info, hash) = try loadRep(source.appendingPathComponent(name))
    let (image, orientation) = orient(raw, dict(surface["anchor"]))
    return Loaded(image: image, orientation: orientation, hash: hash, name: name, renderHash: text(body["sha256"]), info: info, renderPixelsWide: Int(number(surface["pixelsWide"])), renderPixelsHigh: Int(number(surface["pixelsHigh"])))
}

func priorMatch(_ prior: [String: Any]?, _ path: [String], _ recomputed: Int) -> [String: Any] {
    var cursor: Any? = prior
    for key in path { cursor = dict(cursor)[key] }
    let stored = Int(number(cursor))
    return ["prior": stored, "recomputedCrop": recomputed, "agrees": stored == recomputed]
}

func centerSample(_ left: Bitmap, _ right: Bitmap, _ analysis: Analysis) -> Any {
    guard analysis.hasResidual else { return NSNull() }
    let x = (analysis.minX + analysis.maxX) / 2
    let y = (analysis.minY + analysis.maxY) / 2
    guard let a = left.at(x, y), let b = right.at(x, y) else { return NSNull() }
    return ["x": x, "y": y, "reference": rgb(a), "candidate": rgb(b), "delta": delta(a, b)]
}

let scoreEnvironment = (try? String(contentsOf: output.appendingPathComponent("environment.txt"), encoding: .utf8)) ?? ""
if !scoreEnvironment.contains("Apple M1") || !scoreEnvironment.contains("arch=arm64") {
    fputs("environment.txt is not an Apple M1 arm64 score run\n", stderr)
    exit(2)
}
let captureEnvironment = (try? String(contentsOf: source.appendingPathComponent("environment.txt"), encoding: .utf8)) ?? ""
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let rendered = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any]
let priorDocument = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("results.json"))) as! [String: Any]
let renders = rendered["renders"] as! [[String: Any]]
let priorRows = priorDocument["rows"] as! [[String: Any]]
let cases = document["cases"] as! [[String: Any]]
let meanings = ["scroll.axis", "control.edit", "control.action", "list.items", "navigation.destination"]
var rows: [[String: Any]] = []
var plates: [Int: [(String, Analysis, Int, Bool)]] = [:]
var agreementFailures = 0
var rasterNotes: [String: Int] = [:]

for meaning in meanings {
    let positiveCase = cases.first { text($0["meaning"]) == meaning && text($0["id"]) == positiveID(meaning) }!
    let frames = logicalFrames(positiveCase)
    let cropLogical = dict(dict(document["crops"])[meaning])
    let cropPoints = CGRect(x: number(cropLogical["x"]), y: number(cropLogical["y"]), width: number(cropLogical["width"]), height: number(cropLogical["height"]))
    for viewport in document["viewports"] as! [[String: Any]] {
        let width = Int(number(viewport["width"]))
        let height = Int(number(viewport["height"]))
        guard let posA = record(meaning, positiveID(meaning), width, "a", renders),
              let posB = record(meaning, positiveID(meaning), width, "b", renders),
              let negA = record(meaning, negativeID(meaning), width, "a", renders),
              let negB = record(meaning, negativeID(meaning), width, "b", renders),
              let prior = priorRows.first(where: { text($0["meaning"]) == meaning && Int(number($0["width"])) == width }) else {
            rows.append(["meaning": meaning, "width": width, "status": "missing-frozen-png"])
            continue
        }
        let refA = try loadEngine(posA, "swiftui")
        let candA = try loadEngine(posA, "appkit")
        let refB = try loadEngine(posB, "swiftui")
        let candB = try loadEngine(posB, "appkit")
        let negRefA = try loadEngine(negA, "swiftui")
        let negCandA = try loadEngine(negA, "appkit")
        let negRefB = try loadEngine(negB, "swiftui")
        let negCandB = try loadEngine(negB, "appkit")
        let loaded = [refA, candA, refB, candB, negRefA, negCandA, negRefB, negCandB]
        let scale = Double(refA.info.pixelsWide) / Double(width)
        let scaleY = Double(refA.info.pixelsHigh) / Double(height)
        let crop = scaleRect(cropPoints, scale)
        let factor = plateFactor(refA.info.pixelsWide, refA.info.pixelsHigh, width)
        let primary = analyze(refA.image, candA.image, crop, frames, scale, factor, true)
        let repeatRef = analyze(refA.image, refB.image, crop, [], scale, factor, false)
        let repeatCand = analyze(candA.image, candB.image, crop, [], scale, factor, false)
        let negRef = analyze(refA.image, negRefA.image, crop, [], scale, factor, false)
        let negCand = analyze(candA.image, negCandA.image, crop, [], scale, factor, false)
        let repeatNegRef = analyze(negRefA.image, negRefB.image, crop, [], scale, factor, false)
        let repeatNegCand = analyze(negCandA.image, negCandB.image, crop, [], scale, factor, false)
        for part in [primary, repeatRef, repeatCand, negRef, negCand] where part.full.deltaOver20 != part.crop.deltaOver20 + part.residual.deltaOver20 {
            fputs("\(meaning) \(width): full/crop/residual counts do not add\n", stderr)
            exit(3)
        }
        let agreement: [String: Any] = [
            "positive": priorMatch(prior, ["delta", "deltaOver20"], primary.crop.deltaOver20),
            "repeatReference": priorMatch(prior, ["repeat", "swiftui", "deltaOver20"], repeatRef.crop.deltaOver20),
            "repeatCandidate": priorMatch(prior, ["repeat", "appkit", "deltaOver20"], repeatCand.crop.deltaOver20),
            "negativeReference": priorMatch(prior, ["negative", "swiftui", "deltaOver20"], negRef.crop.deltaOver20),
            "negativeCandidate": priorMatch(prior, ["negative", "appkit", "deltaOver20"], negCand.crop.deltaOver20),
        ]
        let agrees = ["positive", "repeatReference", "repeatCandidate", "negativeReference", "negativeCandidate"].allSatisfy { dict(agreement[$0])["agrees"] as? Bool == true }
        if !agrees { agreementFailures += 1 }
        let story = describe(meaning, primary, frames, cropPoints, scale)
        let dominates = story["dominates"] as? Bool == true
        var labelInk: Any = NSNull()
        if meaning == "control.action" {
            let button = frames.first { $0.name == "frame" }!.logical
            let swatch = frames.first { $0.name == "swatch" }!.logical
            let refButton = regionInk(refA.image, scaleRect(button, scale))
            let candButton = regionInk(candA.image, scaleRect(button, scale))
            let refSwatch = regionInk(refA.image, scaleRect(swatch, scale))
            let candSwatch = regionInk(candA.image, scaleRect(swatch, scale))
            labelInk = [
                "referenceFramePixels": refButton.pixels,
                "referenceFrameNonblank": refButton.nonblank,
                "candidateFramePixels": candButton.pixels,
                "candidateFrameNonblank": candButton.nonblank,
                "referenceSwatchNonblank": refSwatch.nonblank,
                "candidateSwatchNonblank": candSwatch.nonblank,
                "buttonPixelPass": "insufficient",
                "reason": refButton.nonblank == 0
                    ? "The source button frame has \(refButton.pixels) pixels and \(refButton.nonblank) nonblank. This capture has no label ink, so it is insufficient for a button pixel pass. Swatch nonblank is \(refSwatch.nonblank) on the source and \(candSwatch.nonblank) on the candidate."
                    : "The source button frame has \(refButton.nonblank) nonblank pixels of \(refButton.pixels). No label glyph was read, so this stays insufficient for a button pixel pass.",
            ]
        }
        let sizesAgree = loaded.allSatisfy { $0.info.pixelsWide == refA.info.pixelsWide && $0.info.pixelsHigh == refA.info.pixelsHigh }
        rasterNotes["\(width):\(refA.info.pixelsWide)x\(refA.info.pixelsHigh):\(refA.info.colorSpace):\(refA.info.bitsPerPixel)", default: 0] += loaded.count
        let green = RGBA(r: 0, g: 140, b: 40, a: 255)
        let orange = RGBA(r: 230, g: 120, b: 0, a: 255)
        var cell = primary.cell
        if primary.hasResidual {
            let box = CGRect(x: Double(primary.minX) / Double(factor), y: Double(primary.minY) / Double(factor), width: Double(primary.maxX - primary.minX + 1) / Double(factor), height: Double(primary.maxY - primary.minY + 1) / Double(factor))
            stroke(&cell, primary.cellW, primary.cellH, box, orange)
        }
        stroke(&cell, primary.cellW, primary.cellH, primary.cellCrop, green)
        var drawn = primary
        drawn.cell = cell
        plates[width, default: []].append((meaning, drawn, primary.full.deltaOver20, dominates))
        rows.append([
            "meaning": meaning,
            "width": width,
            "height": height,
            "scale": jsonNumber(scale),
            "scaleY": jsonNumber(scaleY),
            "uniformScale": scale == scaleY,
            "physical": ["width": refA.info.pixelsWide, "height": refA.info.pixelsHigh],
            "sizesAgree": sizesAgree,
            "unshifted": true,
            "files": [
                "referenceA": fileJSON(refA), "candidateA": fileJSON(candA),
                "referenceB": fileJSON(refB), "candidateB": fileJSON(candB),
                "negativeReferenceA": fileJSON(negRefA), "negativeCandidateA": fileJSON(negCandA),
                "negativeReferenceB": fileJSON(negRefB), "negativeCandidateB": fileJSON(negCandB),
            ],
            "full": pack(primary.full),
            "crop": pack(primary.crop),
            "residual": [
                "count": pack(primary.residual),
                "dominates": dominates,
                "shareOfFullOver20": share(primary.residual.deltaOver20, primary.full.deltaOver20),
                "bounds": boundsJSON(primary, scale),
                "regions": ["cropXRange": primary.cropX, "cropYRange": primary.cropY, "beyondBoth": primary.beside],
                "example": sampleJSON(primary.example),
                "boundsCenter": centerSample(refA.image, candA.image, primary),
                "colorFloors": bucketJSON(primary),
                "declaredFrameXRange": frames.map { ["name": $0.name, "logical": rectJSON($0.logical), "pixels": primary.align[$0.name] ?? 0, "share": share(primary.align[$0.name] ?? 0, primary.residual.deltaOver20)] },
                "status": story["status"] as Any,
                "observed": story["observed"] as Any,
                "unknown": story["unknown"] as Any,
            ],
            "repeat": ["reference": pack(repeatRef.full), "candidate": pack(repeatCand.full)],
            "negative": [
                "id": negativeID(meaning),
                "reference": pack(negRef.full),
                "candidate": pack(negCand.full),
                "referenceResidualOver20": negRef.residual.deltaOver20,
                "candidateResidualOver20": negCand.residual.deltaOver20,
                "repeatReference": pack(repeatNegRef.full),
                "repeatCandidate": pack(repeatNegCand.full),
            ],
            "ink": [
                "referenceFullNonblank": primary.full.nonblankReference,
                "candidateFullNonblank": primary.full.nonblankCandidate,
                "referenceCropNonblank": primary.crop.nonblankReference,
                "candidateCropNonblank": primary.crop.nonblankCandidate,
                "referenceOutsideNonblank": primary.residual.nonblankReference,
                "candidateOutsideNonblank": primary.residual.nonblankCandidate,
                "referenceSupported": primary.full.nonblankReference > 0,
                "candidateSupported": primary.full.nonblankCandidate > 0,
            ],
            "labelInk": labelInk,
            "cropAgreement": agreement,
            "cropAgreementAll": agrees,
            "orientations": loaded.map(\.orientation),
            "priorCropDecision": text(prior["decision"]),
            "declaredFramesInsideCrop": frames.allSatisfy { cropPoints.contains($0.logical) },
            "reading": [
                "fullFrame": primary.full.deltaOver20 == 0 ? "match" : "differ",
                "referenceRepeat": repeatRef.full.deltaOver20 == 0 ? "stable" : "unstable",
                "candidateRepeat": repeatCand.full.deltaOver20 == 0 ? "stable" : "unstable",
                "negativeReferenceSeparated": negRef.full.deltaOver20 > 0,
                "negativeCandidateSeparated": negCand.full.deltaOver20 > 0,
                "referenceInkSupported": primary.full.nonblankReference > 0,
                "candidateInkSupported": primary.full.nonblankCandidate > 0,
                "residualDominates": dominates,
                "buttonPixelPass": meaning == "control.action" ? "insufficient" : "not-applicable",
            ],
        ])
        print("\(meaning) \(width) full=\(primary.full.deltaOver20) crop=\(primary.crop.deltaOver20) residual=\(primary.residual.deltaOver20) dominates=\(dominates) repeat=\(repeatRef.full.deltaOver20)/\(repeatCand.full.deltaOver20) neg=\(negRef.full.deltaOver20)/\(negCand.full.deltaOver20) ink=\(primary.full.nonblankReference)/\(primary.full.nonblankCandidate) agree=\(agrees)")
        fflush(stdout)
    }
}

func writePlate(_ width: Int, _ cells: [(String, Analysis, Int, Bool)]) throws {
    guard let first = cells.first else { return }
    let cellW = first.1.cellW, cellH = first.1.cellH
    let legendH = 22, titleH = 32
    let plateW = cells.count * cellW
    let plateH = legendH + titleH + cellH
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    for (index, item) in cells.enumerated() {
        let originX = index * cellW
        let originY = legendH + titleH
        for y in 0..<cellH {
            for x in 0..<cellW {
                pixels[(originY + y) * plateW + originX + x] = item.1.cell[y * cellW + x]
            }
        }
    }
    let context = CGContext(data: &pixels, width: plateW, height: plateH, bitsPerComponent: 8, bytesPerRow: plateW * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(plateH))
    context.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    let legendFont = NSFont.systemFont(ofSize: 10)
    let titleFont = NSFont.systemFont(ofSize: 11)
    let legend = "\(width) logical. Red: any pixel in the cell has channel Δ>20. Blue: any Δ>0. Green: crop. Orange: outside-crop bounds. * outside dominates."
    (legend as NSString).draw(at: CGPoint(x: 4, y: 4), withAttributes: [.font: legendFont, .foregroundColor: NSColor.black])
    for (index, item) in cells.enumerated() {
        let x = index * cellW + 4
        (item.0 as NSString).draw(at: CGPoint(x: x, y: legendH + 2), withAttributes: [.font: titleFont, .foregroundColor: NSColor.black])
        let line = "\(item.2) / \(item.1.residual.deltaOver20) out\(item.3 ? " *" : "")"
        (line as NSString).draw(at: CGPoint(x: x, y: legendH + 16), withAttributes: [.font: titleFont, .foregroundColor: NSColor.black])
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-full-\(width).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

for (width, cells) in plates.sorted(by: { $0.key < $1.key }) {
    try writePlate(width, cells)
}

let cropPlates = meanings.flatMap { meaning in
    (document["viewports"] as! [[String: Any]]).map { viewport in
        "experiments/style-wrapper-round2/macos-hosted/evidence/plate-\(meaning)-\(Int(number(viewport["width"]))).png"
    }
}
let results: [String: Any] = [
    "method": "Frozen PNGs in macos-hosted/evidence. No window, simulator, or Boat capture. NSBitmapImageRep, anchor orientation only, straight alpha over white, same loader as macos-hosted/score.swift. Unshifted: pixel (x, y) against pixel (x, y). Mismatch is max absolute RGB channel delta above 20. Nonblank ink is any channel below 250. Crop is the plan crop in points times the measured width scale. Residual is the mismatch count outside that rectangle. It dominates when that count exceeds the crop count. Reference is SwiftUI. Candidate is AppKit. Repeats are pass a against pass b. Each negative is that engine's positive against its own negative.",
    "threshold": "max absolute RGB channel delta > 20",
    "alignment": "unshifted",
    "scoreEnvironment": scoreEnvironment,
    "captureEnvironment": captureEnvironment,
    "machine": ["brand": field(scoreEnvironment, "brand"), "arch": field(scoreEnvironment, "arch")],
    "rasters": rasterNotes,
    "cropPlates": cropPlates,
    "plates": [
        "experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-390.png",
        "experiments/style-wrapper-round2/macos-hosted/full-frame/plate-full-1440.png",
    ],
    "rows": rows,
    "cropAgreementFailures": agreementFailures,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
print("cropAgreementFailures=\(agreementFailures)")
if agreementFailures > 0 { exit(1) }
