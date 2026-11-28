import AppKit
import Foundation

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

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN_DIR OUT_DIR\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let rendered = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any]
let renders = rendered["renders"] as! [[String: Any]]
let boundaries = rendered["boundaries"] as! [[String: Any]]
let host = dict(rendered["host"])
let inkPlan = dict(document["ink"])
let nonblankBelow = Int(number(inkPlan["nonblankBelow"]))
let glyphBelow = Int(number(inkPlan["glyphBelow"]))
let contrastAbove = Int(number(inkPlan["contrastAbove"]))
let bezelInsetY = Int(number(inkPlan["bezelInsetY"]))
let cropSpec = dict(document["crop"])

func number(_ value: Any?) -> Double {
    if let value = value as? NSNumber { return value.doubleValue }
    return 0
}
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }
func ints(_ value: Any?) -> [Int] { list(value).map { Int(number($0)) } }

func loadRep(_ url: URL) throws -> Bitmap {
    let data = try Data(contentsOf: url)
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
    return Bitmap(width: width, height: height, pixels: pixels)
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

func loadOriented(_ file: String, _ anchor: [String: Any]) throws -> (Bitmap, String) {
    let raw = try loadRep(source.appendingPathComponent(file))
    if matches(raw, anchor) { return (raw, "png-row-0") }
    let flipped = flip(raw)
    if matches(flipped, anchor) { return (flipped, "flipped-to-match-probe-anchor") }
    return (raw, "anchor-mismatch")
}

func delta(_ a: RGBA, _ b: RGBA) -> Int {
    max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b)))
}

struct DiffCount { var any = 0, over20 = 0, maxDelta = 0, area = 0, nonblankA = 0, nonblankB = 0 }

func compare(_ a: Bitmap, _ b: Bitmap, _ crop: CGRect) -> DiffCount {
    let limit = CGRect(x: 0, y: 0, width: min(a.width, b.width), height: min(a.height, b.height)).intersection(crop)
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
            let left = a.pixels[a.index(x, y)], right = b.pixels[b.index(x, y)]
            if Int(left.r) < nonblankBelow || Int(left.g) < nonblankBelow || Int(left.b) < nonblankBelow { count.nonblankA += 1 }
            if Int(right.r) < nonblankBelow || Int(right.g) < nonblankBelow || Int(right.b) < nonblankBelow { count.nonblankB += 1 }
            let d = delta(left, right)
            if d > 0 { count.any += 1 }
            if d > 20 { count.over20 += 1 }
            if d > count.maxDelta { count.maxDelta = d }
        }
    }
    return count
}

func pack(_ count: DiffCount) -> [String: Any] {
    ["pixels": count.area, "deltaOver0": count.any, "deltaOver20": count.over20, "maxDelta": count.maxDelta, "nonblankReference": count.nonblankA, "nonblankCandidate": count.nonblankB]
}

struct Ink {
    var nonblank = 0
    var glyph = 0
    var contrast = 0
    var area = 0
    var glyphBox: [String: Int] = ["x": 0, "y": 0, "width": 0, "height": 0]
    var bezel: [Int] = []
    var button: [String: Double] = [:]
}

func measure(_ image: Bitmap, _ button: CGRect, _ scale: Double) -> Ink {
    var ink = Ink()
    ink.button = ["x": button.minX, "y": button.minY, "width": button.width, "height": button.height]
    let x0 = max(0, Int((button.minX * scale).rounded()))
    let y0 = max(0, Int((button.minY * scale).rounded()))
    let x1 = min(image.width, Int((button.maxX * scale).rounded()))
    let y1 = min(image.height, Int((button.maxY * scale).rounded()))
    guard x1 > x0, y1 > y0 else { return ink }
    ink.area = (x1 - x0) * (y1 - y0)
    let sampleX = min(x1 - 1, max(x0, (x0 + x1) / 2))
    let sampleY = min(y1 - 1, max(y0, y0 + bezelInsetY))
    let sample = image.pixels[image.index(sampleX, sampleY)]
    ink.bezel = [Int(sample.r), Int(sample.g), Int(sample.b)]
    var minX = image.width, minY = image.height, maxX = -1, maxY = -1
    for y in y0..<y1 {
        for x in x0..<x1 {
            let pixel = image.pixels[image.index(x, y)]
            let r = Int(pixel.r), g = Int(pixel.g), b = Int(pixel.b)
            if r < nonblankBelow || g < nonblankBelow || b < nonblankBelow { ink.nonblank += 1 }
            if r < glyphBelow && g < glyphBelow && b < glyphBelow {
                ink.glyph += 1
                minX = min(minX, x); minY = min(minY, y); maxX = max(maxX, x); maxY = max(maxY, y)
            }
            if max(abs(r - Int(sample.r)), abs(g - Int(sample.g)), abs(b - Int(sample.b))) > contrastAbove { ink.contrast += 1 }
        }
    }
    if maxX >= minX {
        ink.glyphBox = ["x": minX, "y": minY, "width": maxX - minX + 1, "height": maxY - minY + 1]
    }
    return ink
}

func packInk(_ ink: Ink) -> [String: Any] {
    [
        "nonblank": ink.nonblank,
        "glyph": ink.glyph,
        "contrast": ink.contrast,
        "area": ink.area,
        "glyphBox": ink.glyphBox,
        "bezel": ink.bezel,
        "button": ink.button,
    ]
}

struct Loaded {
    var image: Bitmap
    var orientation: String
    var behavior: [String: Any]
    var surface: [String: Any]
    var file: String
    var sha: String
}

func loadEngine(_ row: [String: Any], _ engine: String) throws -> Loaded {
    let body = dict(row[engine])
    let surface = dict(body["surface"])
    let (image, orientation) = try loadOriented(text(body["file"]), dict(surface["anchor"]))
    return Loaded(image: image, orientation: orientation, behavior: dict(body["behavior"]), surface: surface, file: text(body["file"]), sha: text(body["sha256"]))
}

func record(_ id: String, _ width: Int, _ pass: String, _ pool: [[String: Any]]) -> [String: Any]? {
    pool.first { text($0["id"]) == id && Int(number($0["width"])) == width && text($0["pass"]) == pass }
}

func failedChecks(_ behavior: [String: Any]) -> [String] {
    list(behavior["checks"]).compactMap { item -> String? in
        let check = dict(item)
        return (check["pass"] as? Bool) == true ? nil : text(check["name"])
    }
}

func summary(_ behavior: [String: Any]) -> [String: Any] { dict(behavior["summary"]) }

func cropRect(_ scale: Double) -> CGRect {
    CGRect(
        x: number(cropSpec["x"]) * scale,
        y: number(cropSpec["y"]) * scale,
        width: number(cropSpec["width"]) * scale,
        height: number(cropSpec["height"]) * scale
    )
}

func fullRect(_ image: Bitmap) -> CGRect { CGRect(x: 0, y: 0, width: image.width, height: image.height) }

func buttonRect(_ loaded: Loaded) -> CGRect {
    let rect = dict(loaded.surface["measuredButton"])
    return CGRect(x: number(rect["x"]), y: number(rect["y"]), width: number(rect["width"]), height: number(rect["height"]))
}

func insideCrop(_ button: CGRect, _ scale: Double) -> Bool {
    let crop = CGRect(x: number(cropSpec["x"]), y: number(cropSpec["y"]), width: number(cropSpec["width"]), height: number(cropSpec["height"]))
    return crop.insetBy(dx: -0.5, dy: -0.5).contains(button)
}

func writePNG(_ image: Bitmap, _ url: URL) throws {
    var pixels = image.pixels
    guard let context = CGContext(
        data: &pixels,
        width: image.width,
        height: image.height,
        bitsPerComponent: 8,
        bytesPerRow: image.width * 4,
        space: CGColorSpace(name: CGColorSpace.sRGB)!,
        bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue
    ), let cg = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let rep = NSBitmapImageRep(cgImage: cg)
    guard let data = rep.representation(using: .png, properties: [:]) else { throw CocoaError(.fileWriteUnknown) }
    try data.write(to: url)
}

func cropImage(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 { for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) } }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

func deltaImage(_ left: Bitmap, _ right: Bitmap) -> Bitmap {
    let width = min(left.width, right.width), height = min(left.height, right.height)
    var pixels: [RGBA] = []
    pixels.reserveCapacity(width * height)
    for y in 0..<height {
        for x in 0..<width {
            let d = delta(left.pixels[left.index(x, y)], right.pixels[right.index(x, y)])
            if d > 20 { pixels.append(RGBA(r: 196, g: 32, b: 42, a: 255)) }
            else if d > 0 { pixels.append(RGBA(r: 176, g: 176, b: 255, a: 255)) }
            else { pixels.append(RGBA(r: 255, g: 255, b: 255, a: 255)) }
        }
    }
    return Bitmap(width: width, height: height, pixels: pixels)
}

func plate(_ rows: [(String, Bitmap, Bitmap)], _ headings: [String], _ url: URL) throws {
    guard let first = rows.first else { return }
    let cellW = first.1.width, cellH = first.1.height
    let label = 18
    let columnCount = 3
    let plateW = columnCount * cellW
    let plateH = rows.count * (cellH + label)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in rows.enumerated() {
        let top = rowIndex * (cellH + label) + label
        let images = [row.1, row.2, deltaImage(row.1, row.2)]
        for (column, image) in images.enumerated() {
            for y in 0..<min(cellH, image.height) {
                for x in 0..<min(cellW, image.width) { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) }
            }
        }
    }
    let context = CGContext(data: &pixels, width: plateW, height: plateH, bitsPerComponent: 8, bytesPerRow: plateW * 4, space: CGColorSpace(name: CGColorSpace.sRGB)!, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    context.translateBy(x: 0, y: CGFloat(plateH))
    context.scaleBy(x: 1, y: -1)
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(cgContext: context, flipped: true)
    let attributes: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 12), .foregroundColor: NSColor.black]
    for (rowIndex, row) in rows.enumerated() {
        let y = rowIndex * (cellH + label)
        let titles = [row.0 + " " + headings[0], headings[1], "delta"]
        for (column, title) in titles.enumerated() {
            (title as NSString).draw(at: CGPoint(x: column * cellW + 4, y: y + 2), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let rep = NSBitmapImageRep(cgImage: image)
    guard let data = rep.representation(using: .png, properties: [:]) else { throw CocoaError(.fileWriteUnknown) }
    try data.write(to: url)
}

func saveCrops(_ id: String, _ width: Int, _ reference: Bitmap, _ candidate: Bitmap, _ crop: CGRect) throws {
    let left = cropImage(reference, crop)
    let right = cropImage(candidate, crop)
    try writePNG(left, output.appendingPathComponent("label-crop-swiftui-\(id)-\(width).png"))
    try writePNG(right, output.appendingPathComponent("label-crop-appkit-\(id)-\(width).png"))
    try writePNG(deltaImage(left, right), output.appendingPathComponent("label-crop-delta-\(id)-\(width).png"))
}

var failures: [String] = []
func fail(_ message: String) { failures.append(message) }

let widths = (document["viewports"] as! [[String: Any]]).map { Int(number($0["width"])) }
var rows: [[String: Any]] = []
var boundaryRows: [[String: Any]] = []

for width in widths {
    guard let posA = record("positive", width, "a", renders),
          let posB = record("positive", width, "b", renders),
          let disA = record("disabled", width, "a", renders),
          let disB = record("disabled", width, "b", renders),
          let labelA = record("plan-label", width, "a", renders),
          let labelB = record("plan-label", width, "b", renders),
          let enabledA = record("plan-enabled", width, "a", renders),
          let enabledB = record("plan-enabled", width, "b", renders) else {
        fail("missing render at \(width)")
        continue
    }
    let positiveRef = try loadEngine(posA, "swiftui")
    let positiveCand = try loadEngine(posA, "appkit")
    let scale = Double(positiveRef.image.width) / Double(width)
    let crop = cropRect(scale)
    let full = fullRect(positiveRef.image)
    let disabledRef = try loadEngine(disA, "swiftui")
    let disabledCand = try loadEngine(disA, "appkit")
    let disabledRefB = try loadEngine(disB, "swiftui")
    let disabledCandB = try loadEngine(disB, "appkit")
    let planLabelRef = try loadEngine(labelA, "swiftui")
    let planLabelCand = try loadEngine(labelA, "appkit")
    let planLabelRefB = try loadEngine(labelB, "swiftui")
    let planLabelCandB = try loadEngine(labelB, "appkit")
    let planEnabledRef = try loadEngine(enabledA, "swiftui")
    let planEnabledCand = try loadEngine(enabledA, "appkit")
    let planEnabledRefB = try loadEngine(enabledB, "swiftui")
    let planEnabledCandB = try loadEngine(enabledB, "appkit")
    let positiveRefB = try loadEngine(posB, "swiftui")
    let positiveCandB = try loadEngine(posB, "appkit")

    let loaded: [(String, Loaded, Loaded, Loaded, Loaded)] = [
        ("positive", positiveRef, positiveCand, positiveRefB, positiveCandB),
        ("disabled", disabledRef, disabledCand, disabledRefB, disabledCandB),
        ("plan-label", planLabelRef, planLabelCand, planLabelRefB, planLabelCandB),
        ("plan-enabled", planEnabledRef, planEnabledCand, planEnabledRefB, planEnabledCandB),
    ]
    for item in loaded {
        for engine in [item.1, item.2, item.3, item.4] {
            if engine.image.width != positiveRef.image.width || engine.image.height != positiveRef.image.height {
                fail("\(item.0) \(width) size \(engine.image.width)x\(engine.image.height)")
            }
            if engine.orientation == "anchor-mismatch" { fail("\(item.0) \(width) anchor") }
            let logicalH = Int(number(engine.surface["logicalHeight"]))
            let logicalW = Int(number(engine.surface["logicalWidth"]))
            let expectedW = Int((Double(logicalW) * number(engine.surface["backingScaleFactor"])).rounded())
            let expectedH = Int((Double(logicalH) * number(engine.surface["backingScaleFactor"])).rounded())
            if engine.image.width != expectedW || engine.image.height != expectedH {
                fail("\(item.0) \(width) backing size")
            }
        }
    }

    func rowResult(_ id: String, _ ref: Loaded, _ cand: Loaded, _ refB: Loaded, _ candB: Loaded, _ decision: String, _ cause: String, _ extra: [String: Any]) -> [String: Any] {
        let refInk = measure(ref.image, buttonRect(ref), scale)
        let candInk = measure(cand.image, buttonRect(cand), scale)
        var result: [String: Any] = [
            "id": id,
            "width": width,
            "height": Int(number(posA["height"])),
            "decision": decision,
            "cause": cause,
            "scale": scale,
            "crop": pack(compare(ref.image, cand.image, crop)),
            "full": pack(compare(ref.image, cand.image, full)),
            "repeat": [
                "swiftui": pack(compare(ref.image, refB.image, full)),
                "appkit": pack(compare(cand.image, candB.image, full)),
            ],
            "ink": ["swiftui": packInk(refInk), "appkit": packInk(candInk)],
            "behavior": [
                "swiftui": failedChecks(ref.behavior),
                "appkit": failedChecks(cand.behavior),
                "swiftuiSummary": summary(ref.behavior),
                "appkitSummary": summary(cand.behavior),
            ],
            "orientation": [ref.orientation, cand.orientation, refB.orientation, candB.orientation],
            "sha256": ["swiftui": ref.sha, "appkit": cand.sha, "swiftuiRepeat": refB.sha, "appkitRepeat": candB.sha],
            "buttonInsideCrop": ["swiftui": insideCrop(buttonRect(ref), scale), "appkit": insideCrop(buttonRect(cand), scale)],
            "loss": dict(posA["loss"]),
        ]
        for (key, value) in extra { result[key] = value }
        return result
    }

    let positiveCrop = compare(positiveRef.image, positiveCand.image, crop)
    let positiveFull = compare(positiveRef.image, positiveCand.image, full)
    let positiveRepeatRef = compare(positiveRef.image, positiveRefB.image, full)
    let positiveRepeatCand = compare(positiveCand.image, positiveCandB.image, full)
    let positiveRefInk = measure(positiveRef.image, buttonRect(positiveRef), scale)
    let positiveCandInk = measure(positiveCand.image, buttonRect(positiveCand), scale)
    let positiveBehavior = failedChecks(positiveRef.behavior).isEmpty && failedChecks(positiveCand.behavior).isEmpty
    let positiveStable = positiveRepeatRef.over20 == 0 && positiveRepeatCand.over20 == 0
    let positiveDecision: String
    if positiveRefInk.glyph < 1 || positiveCandInk.glyph < 1 {
        positiveDecision = "label-not-captured"
        fail("positive \(width) glyph \(positiveRefInk.glyph)/\(positiveCandInk.glyph)")
    } else if !positiveBehavior {
        positiveDecision = "measured-mismatch"
        fail("positive \(width) behavior")
    } else if !insideCrop(buttonRect(positiveRef), scale) || !insideCrop(buttonRect(positiveCand), scale) {
        positiveDecision = "crop-missed-button"
        fail("positive \(width) crop missed the measured button")
    } else if !positiveStable {
        positiveDecision = "measured-unstable"
        fail("positive \(width) repeat")
    } else if positiveCrop.over20 == 0 && positiveFull.over20 == 0 {
        positiveDecision = "measured-match"
    } else {
        positiveDecision = "measured-behavior"
    }
    let positiveCause = "SwiftUI Button “\(text(summary(positiveRef.behavior)["label"]))” glyph \(positiveRefInk.glyph) inside \(Int(buttonRect(positiveRef).width))×\(Int(buttonRect(positiveRef).height)) at \(NSStringFromRect(buttonRect(positiveRef))). AppKit NSButton “\(text(summary(positiveCand.behavior)["label"]))” glyph \(positiveCandInk.glyph) inside \(Int(buttonRect(positiveCand).width))×\(Int(buttonRect(positiveCand).height)). Clicks \(number(summary(positiveRef.behavior)["clicks"])) and \(number(summary(positiveCand.behavior)["clicks"])) after the bitmap. Crop deltaOver20 \(positiveCrop.over20). Full-frame deltaOver20 \(positiveFull.over20)."
    rows.append(rowResult("positive", positiveRef, positiveCand, positiveRefB, positiveCandB, positiveDecision, positiveCause, [:]))

    let disabledSepRef = compare(positiveRef.image, disabledRef.image, crop)
    let disabledSepCand = compare(positiveCand.image, disabledCand.image, crop)
    let disabledBehavior = failedChecks(disabledRef.behavior).isEmpty && failedChecks(disabledCand.behavior).isEmpty
    let disabledClicks = number(summary(disabledRef.behavior)["clicks"]) == 0 && number(summary(positiveRef.behavior)["clicks"]) == 1 && number(summary(disabledCand.behavior)["clicks"]) == 0 && number(summary(positiveCand.behavior)["clicks"]) == 1
    let disabledStable = compare(disabledRef.image, disabledRefB.image, full).over20 == 0 && compare(disabledCand.image, disabledCandB.image, full).over20 == 0
    let disabledRefInk = measure(disabledRef.image, buttonRect(disabledRef), scale)
    let disabledCandInk = measure(disabledCand.image, buttonRect(disabledCand), scale)
    let disabledDecision: String
    if !disabledBehavior || !disabledClicks {
        disabledDecision = "measured-mismatch"
        fail("disabled \(width) behavior")
    } else if disabledSepRef.over20 == 0 || disabledSepCand.over20 == 0 {
        disabledDecision = "negative-control-failed"
        fail("disabled \(width) pixels did not separate")
    } else if disabledRefInk.nonblank < 1 || disabledCandInk.nonblank < 1 || disabledRefInk.contrast < 1 || disabledCandInk.contrast < 1 {
        disabledDecision = "label-not-captured"
        fail("disabled \(width) blank button nonblank \(disabledRefInk.nonblank)/\(disabledCandInk.nonblank) contrast \(disabledRefInk.contrast)/\(disabledCandInk.contrast)")
    } else if !disabledStable {
        disabledDecision = "measured-unstable"
        fail("disabled \(width) repeat")
    } else if compare(disabledRef.image, disabledCand.image, crop).over20 == 0 {
        disabledDecision = "measured-match"
    } else {
        disabledDecision = "measured-behavior"
    }
    let disabledCause = "Enabled clicks 1 and disabled clicks 0 on both engines. Disabled nonblank inside the button is SwiftUI \(disabledRefInk.nonblank) and AppKit \(disabledCandInk.nonblank); dark glyph pixels are \(disabledRefInk.glyph) and \(disabledCandInk.glyph). Contrast against the bezel sample is \(disabledRefInk.contrast) and \(disabledCandInk.contrast). Separation from the enabled button is \(disabledSepRef.over20) and \(disabledSepCand.over20)."
    rows.append(rowResult("disabled", disabledRef, disabledCand, disabledRefB, disabledCandB, disabledDecision, disabledCause, [
        "separatedFromPositive": ["swiftui": pack(disabledSepRef), "appkit": pack(disabledSepCand)],
    ]))

    func planRow(_ id: String, _ ref: Loaded, _ cand: Loaded, _ refB: Loaded, _ candB: Loaded) {
        let sourceMove = compare(positiveRef.image, ref.image, full)
        let candidateMove = compare(positiveCand.image, cand.image, full)
        let candidateCrop = compare(positiveCand.image, cand.image, crop)
        let behaviorOK = failedChecks(ref.behavior).isEmpty && failedChecks(cand.behavior).isEmpty
        let stable = compare(ref.image, refB.image, full).over20 == 0 && compare(cand.image, candB.image, full).over20 == 0
        let decision: String
        if sourceMove.over20 != 0 {
            decision = "source-moved"
            fail("\(id) \(width) source moved \(sourceMove.over20)")
        } else if candidateCrop.over20 == 0 {
            decision = "plan-edit-invisible"
            fail("\(id) \(width) candidate did not move")
        } else if !behaviorOK {
            decision = "measured-mismatch"
            fail("\(id) \(width) behavior")
        } else if !stable {
            decision = "measured-unstable"
            fail("\(id) \(width) repeat")
        } else {
            decision = "plan-only-diverged"
        }
        let refSummary = summary(ref.behavior)
        let candSummary = summary(cand.behavior)
        let cause = "Source stayed “\(text(refSummary["label"]))” enabled \(refSummary["enabled"] as? Bool == true) clicks \(number(refSummary["clicks"])), full-frame deltaOver20 \(sourceMove.over20) against the positive source. Candidate became “\(text(candSummary["label"]))” enabled \(candSummary["enabled"] as? Bool == true) clicks \(number(candSummary["clicks"])), crop deltaOver20 \(candidateCrop.over20) and full-frame deltaOver20 \(candidateMove.over20) against the positive candidate."
        rows.append(rowResult(id, ref, cand, refB, candB, decision, cause, [
            "againstPositive": ["swiftui": pack(sourceMove), "appkit": pack(candidateMove), "appkitCrop": pack(candidateCrop)],
        ]))
    }
    planRow("plan-label", planLabelRef, planLabelCand, planLabelRefB, planLabelCandB)
    planRow("plan-enabled", planEnabledRef, planEnabledCand, planEnabledRefB, planEnabledCandB)

    try saveCrops("positive", width, positiveRef.image, positiveCand.image, crop)
    try saveCrops("disabled", width, disabledRef.image, disabledCand.image, crop)
    try saveCrops("plan-label", width, planLabelRef.image, planLabelCand.image, crop)
    try saveCrops("plan-enabled", width, planEnabledRef.image, planEnabledCand.image, crop)
    for (id, ref, cand) in [("positive", positiveRef, positiveCand), ("disabled", disabledRef, disabledCand), ("plan-label", planLabelRef, planLabelCand), ("plan-enabled", planEnabledRef, planEnabledCand)] {
        try writePNG(deltaImage(ref.image, cand.image), output.appendingPathComponent("delta-whole-\(id)-\(width).png"))
    }
    try plate([
        ("positive", cropImage(positiveRef.image, crop), cropImage(positiveCand.image, crop)),
        ("disabled", cropImage(disabledRef.image, crop), cropImage(disabledCand.image, crop)),
    ], ["SwiftUI", "AppKit"], output.appendingPathComponent("plate-control.action-\(width).png"))
    try plate([("plan-label", cropImage(planLabelRef.image, crop), cropImage(planLabelCand.image, crop))], ["SwiftUI", "AppKit"], output.appendingPathComponent("plate-plan-label-\(width).png"))
    try plate([("plan-enabled", cropImage(planEnabledRef.image, crop), cropImage(planEnabledCand.image, crop))], ["SwiftUI", "AppKit"], output.appendingPathComponent("plate-plan-enabled-\(width).png"))

    if let pressedA = record("pressed", width, "a", boundaries), let pressedB = record("pressed", width, "b", boundaries) {
        let ref = try loadEngine(pressedA, "swiftui")
        let cand = try loadEngine(pressedA, "appkit")
        let refDelta = compare(positiveRef.image, ref.image, crop)
        let candDelta = compare(positiveCand.image, cand.image, crop)
        let refFull = compare(positiveRef.image, ref.image, full)
        let candFull = compare(positiveCand.image, cand.image, full)
        let pressedRefB = try loadEngine(pressedB, "swiftui")
        let pressedCandB = try loadEngine(pressedB, "appkit")
        let repeatOK = compare(ref.image, pressedRefB.image, full).over20 == 0 && compare(cand.image, pressedCandB.image, full).over20 == 0
        let refInk = measure(ref.image, buttonRect(ref), scale)
        let candInk = measure(cand.image, buttonRect(cand), scale)
        let decision = (refDelta.over20 > 0 || candDelta.over20 > 0) ? "pressed-differs" : "pressed-matches-rest"
        let cause = "Rest versus pressed crop deltaOver20 is SwiftUI \(refDelta.over20) and AppKit \(candDelta.over20). Full-frame \(refFull.over20) and \(candFull.over20). Pressed glyph pixels \(refInk.glyph) and \(candInk.glyph). Repeat \(repeatOK ? "stable" : "unstable"). SwiftUI holds mouseDown across the capture. AppKit sets isHighlighted and does not send the action."
        boundaryRows.append([
            "id": "pressed",
            "width": width,
            "decision": decision,
            "cause": cause,
            "crop": ["swiftui": pack(refDelta), "appkit": pack(candDelta)],
            "full": ["swiftui": pack(refFull), "appkit": pack(candFull)],
            "ink": ["swiftui": packInk(refInk), "appkit": packInk(candInk)],
            "repeatStable": repeatOK,
        ])
        try plate([
            ("SwiftUI", cropImage(positiveRef.image, crop), cropImage(ref.image, crop)),
            ("AppKit", cropImage(positiveCand.image, crop), cropImage(cand.image, crop)),
        ], ["rest", "pressed"], output.appendingPathComponent("plate-pressed-\(width).png"))
    } else {
        fail("pressed \(width) missing")
    }

    if let systemA = record("system-appearance", width, "a", boundaries), let systemB = record("system-appearance", width, "b", boundaries) {
        let ref = try loadEngine(systemA, "swiftui")
        let cand = try loadEngine(systemA, "appkit")
        let refDelta = compare(positiveRef.image, ref.image, crop)
        let candDelta = compare(positiveCand.image, cand.image, crop)
        let refInk = measure(ref.image, buttonRect(ref), scale)
        let candInk = measure(cand.image, buttonRect(cand), scale)
        let systemRefB = try loadEngine(systemB, "swiftui")
        let systemCandB = try loadEngine(systemB, "appkit")
        let repeatOK = compare(ref.image, systemRefB.image, full).over20 == 0 && compare(cand.image, systemCandB.image, full).over20 == 0
        let lost = refInk.glyph == 0 && candInk.glyph == 0 && positiveRefInk.glyph > 0 && positiveCandInk.glyph > 0
        let decision = lost ? "appearance-loss" : "appearance-retained"
        let cause = "Process appearance \(text(host["appearance"])). System-appearance glyph pixels are SwiftUI \(refInk.glyph) and AppKit \(candInk.glyph); nonblank inside the measured button is \(refInk.nonblank) and \(candInk.nonblank). Aqua rest glyphs are \(positiveRefInk.glyph) and \(positiveCandInk.glyph). Crop delta from aqua is \(refDelta.over20) and \(candDelta.over20). Clicks under the blank paint are \(number(summary(ref.behavior)["clicks"])) and \(number(summary(cand.behavior)["clicks"])). Repeat \(repeatOK ? "stable" : "unstable")."
        boundaryRows.append([
            "id": "system-appearance",
            "width": width,
            "decision": decision,
            "cause": cause,
            "crop": ["swiftui": pack(refDelta), "appkit": pack(candDelta)],
            "ink": ["swiftui": packInk(refInk), "appkit": packInk(candInk)],
            "effectiveAppearance": ["swiftui": text(ref.surface["effectiveAppearance"]), "appkit": text(cand.surface["effectiveAppearance"])],
            "clicks": ["swiftui": number(summary(ref.behavior)["clicks"]), "appkit": number(summary(cand.behavior)["clicks"])],
            "repeatStable": repeatOK,
        ])
        try plate([
            ("SwiftUI", cropImage(positiveRef.image, crop), cropImage(ref.image, crop)),
            ("AppKit", cropImage(positiveCand.image, crop), cropImage(cand.image, crop)),
        ], ["aqua", "system"], output.appendingPathComponent("plate-system-appearance-\(width).png"))
        try saveCrops("system-appearance", width, ref.image, cand.image, crop)
    } else {
        fail("system \(width) missing")
    }

    if let cellA = record("cell-draw", width, "a", boundaries), let cellB = record("cell-draw", width, "b", boundaries) {
        let windowPaint = try loadEngine(cellA, "window")
        let cellPaint = try loadEngine(cellA, "cell")
        let cropDelta = compare(windowPaint.image, cellPaint.image, crop)
        let fullDelta = compare(windowPaint.image, cellPaint.image, full)
        let windowInk = measure(windowPaint.image, buttonRect(windowPaint), scale)
        let cellInk = measure(cellPaint.image, buttonRect(cellPaint), scale)
        let windowB = try loadEngine(cellB, "window")
        let cellBPaint = try loadEngine(cellB, "cell")
        let repeatOK = compare(windowPaint.image, windowB.image, full).over20 == 0 && compare(cellPaint.image, cellBPaint.image, full).over20 == 0
        let decision = cropDelta.over20 > 0 ? "cell-draw-loss" : "cell-draw-matches-window"
        let cause = "NSCell.draw glyph \(cellInk.glyph) versus the same NSButton's cacheDisplay glyph \(windowInk.glyph). Crop deltaOver20 \(cropDelta.over20). Full-frame deltaOver20 \(fullDelta.over20). The cell was drawn before the button joined a window and composited at the fixed origin. Repeat \(repeatOK ? "stable" : "unstable")."
        boundaryRows.append([
            "id": "cell-draw",
            "width": width,
            "decision": decision,
            "cause": cause,
            "crop": pack(cropDelta),
            "full": pack(fullDelta),
            "ink": ["window": packInk(windowInk), "cell": packInk(cellInk)],
            "repeatStable": repeatOK,
        ])
        try plate([("cell-draw", cropImage(windowPaint.image, crop), cropImage(cellPaint.image, crop))], ["window", "cell"], output.appendingPathComponent("plate-cell-draw-\(width).png"))
        try writePNG(cropImage(windowPaint.image, crop), output.appendingPathComponent("label-crop-window-cell-draw-\(width).png"))
        try writePNG(cropImage(cellPaint.image, crop), output.appendingPathComponent("label-crop-cell-cell-draw-\(width).png"))
        try writePNG(deltaImage(cropImage(windowPaint.image, crop), cropImage(cellPaint.image, crop)), output.appendingPathComponent("label-crop-delta-cell-draw-\(width).png"))
    } else {
        fail("cell \(width) missing")
    }
}

let outputObject: [String: Any] = [
    "directory": "experiments/style-wrapper-round2/macos-button-label",
    "host": host,
    "thresholds": [
        "mismatch": "max channel absolute difference > 20",
        "nonblankBelow": nonblankBelow,
        "glyphBelow": glyphBelow,
        "contrastAbove": contrastAbove,
        "bezelInsetY": bezelInsetY,
        "crop": cropSpec,
    ],
    "rows": rows,
    "boundaries": boundaryRows,
    "failures": failures,
]
let data = try JSONSerialization.data(withJSONObject: outputObject, options: [.prettyPrinted, .sortedKeys])
try data.write(to: output.appendingPathComponent("results.json"))
if failures.isEmpty {
    fputs("score ok rows \(rows.count) boundaries \(boundaryRows.count)\n", stdout)
} else {
    fputs("score failed\n\(failures.joined(separator: "\n"))\n", stderr)
    exit(1)
}
