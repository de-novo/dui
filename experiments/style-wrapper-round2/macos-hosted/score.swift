import AppKit
import Foundation
import UniformTypeIdentifiers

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
let independenceRenders = rendered["independence"] as! [[String: Any]]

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
            // Straight alpha over the window's white background. Transparent cache holes are not ink.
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
            if left.r < 250 || left.g < 250 || left.b < 250 { count.nonblankA += 1 }
            if right.r < 250 || right.g < 250 || right.b < 250 { count.nonblankB += 1 }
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

func record(_ meaning: String, _ id: String, _ width: Int, _ pass: String, _ pool: [[String: Any]]) -> [String: Any]? {
    pool.first { text($0["meaning"]) == meaning && text($0["id"]) == id && Int(number($0["width"])) == width && text($0["pass"]) == pass }
}

func engineFile(_ row: [String: Any], _ engine: String) -> (String, [String: Any]) {
    let body = dict(row[engine])
    return (text(body["file"]), dict(body["surface"]))
}

struct Loaded {
    var image: Bitmap
    var orientation: String
    var behavior: [String: Any]
    var surface: [String: Any]
}

func loadEngine(_ row: [String: Any], _ engine: String) throws -> Loaded {
    let body = dict(row[engine])
    let surface = dict(body["surface"])
    let (image, orientation) = try loadOriented(text(body["file"]), dict(surface["anchor"]))
    return Loaded(image: image, orientation: orientation, behavior: dict(body["behavior"]), surface: surface)
}

func cropOf(_ meaning: String, _ scale: Double) -> CGRect {
    let crop = dict(dict(document["crops"])[meaning])
    return CGRect(x: number(crop["x"]) * scale, y: number(crop["y"]) * scale, width: number(crop["width"]) * scale, height: number(crop["height"]) * scale)
}

func failedChecks(_ behavior: [String: Any]) -> [String] {
    list(behavior["checks"]).compactMap { item -> String? in
        let check = dict(item)
        return (check["pass"] as? Bool) == true ? nil : text(check["name"])
    }
}

func summary(_ behavior: [String: Any]) -> [String: Any] { dict(behavior["summary"]) }

let meanings = ["control.edit", "control.action", "list.items", "scroll.axis", "navigation.destination"]
var rows: [[String: Any]] = []
var plates: [(String, Int, String, Bitmap, Bitmap)] = []

for item in document["cases"] as! [[String: Any]] {
    let meaning = text(item["meaning"])
    let id = text(item["id"])
    let role = text(item["role"])
    guard role == "positive" || role == "negative" else { continue }
    for viewport in document["viewports"] as! [[String: Any]] {
        let width = Int(number(viewport["width"]))
        guard let positive = record(meaning, "positive", width, "a", renders) ?? (id == "positive" || id == "detail" ? record(meaning, id, width, "a", renders) : nil) else { continue }
        // Pairing is done once from the positive id, below.
        _ = positive
    }
}

func positiveID(_ meaning: String) -> String {
    if meaning == "navigation.destination" { return "detail" }
    return "positive"
}
func negativeID(_ meaning: String) -> String {
    switch meaning {
    case "control.edit", "control.action": return "disabled"
    case "list.items": return "reversed-keys"
    case "scroll.axis": return "zero-offset"
    case "navigation.destination": return "other"
    default: return ""
    }
}

for meaning in meanings {
    let positiveCase = (document["cases"] as! [[String: Any]]).first { text($0["meaning"]) == meaning && text($0["id"]) == positiveID(meaning) }!
    let loss = dict(positiveCase["loss"])
    for viewport in document["viewports"] as! [[String: Any]] {
        let width = Int(number(viewport["width"]))
        let height = Int(number(viewport["height"]))
        guard let posA = record(meaning, positiveID(meaning), width, "a", renders),
              let posB = record(meaning, positiveID(meaning), width, "b", renders),
              let negA = record(meaning, negativeID(meaning), width, "a", renders),
              let negB = record(meaning, negativeID(meaning), width, "b", renders) else {
            rows.append(["meaning": meaning, "width": width, "decision": "capture-failed", "cause": "A pass was missing from renders.json."])
            continue
        }
        let refA = try loadEngine(posA, "swiftui")
        let candA = try loadEngine(posA, "appkit")
        let refB = try loadEngine(posB, "swiftui")
        let candB = try loadEngine(posB, "appkit")
        let negRef = try loadEngine(negA, "swiftui")
        let negCand = try loadEngine(negA, "appkit")
        let scale = Double(refA.image.width) / Double(width)
        let crop = cropOf(meaning, scale)
        let against = compare(refA.image, candA.image, crop)
        let repeatRef = compare(refA.image, refB.image, crop)
        let repeatCand = compare(candA.image, candB.image, crop)
        let negRefDelta = compare(refA.image, negRef.image, crop)
        let negCandDelta = compare(candA.image, negCand.image, crop)
        let refFailures = failedChecks(refA.behavior)
        let candFailures = failedChecks(candA.behavior)
        let negRefFailures = failedChecks(negRef.behavior)
        let negCandFailures = failedChecks(negCand.behavior)
        let blank = against.nonblankA == 0 || against.nonblankB == 0
        let behaviorPass = refFailures.isEmpty && candFailures.isEmpty && negRefFailures.isEmpty && negCandFailures.isEmpty
        let negativePixels = negRefDelta.over20 > 0 || negCandDelta.over20 > 0
        let negativeBehavior = negativeSeparated(meaning, summary(refA.behavior), summary(negRef.behavior)) && negativeSeparated(meaning, summary(candA.behavior), summary(negCand.behavior))
        let repeatStable = repeatRef.over20 == 0 && repeatCand.over20 == 0
        let orientations = [refA.orientation, candA.orientation, refB.orientation, candB.orientation]
        var outside: [String: Any] = [:]
        if meaning == "scroll.axis" {
            outside = scrollOutside(refA, candA, negRef, negCand, positiveCase, scale)
        }
        let decision: String
        if blank || orientations.contains("anchor-mismatch") {
            decision = "capture-failed"
        } else if !behaviorPass {
            decision = "measured-mismatch"
        } else if !negativePixels || !negativeBehavior {
            decision = "negative-control-failed"
        } else if !repeatStable {
            decision = "measured-unstable"
        } else if against.over20 == 0 {
            decision = "measured-match"
        } else {
            decision = "measured-behavior"
        }
        var buttonInk: [String: Any] = [:]
        if meaning == "control.action" {
            buttonInk = [
                "swiftui": frameInk(refA.image, positiveCase, scale),
                "appkit": frameInk(candA.image, positiveCase, scale),
            ]
        }
        let cause = causeText(meaning, decision, refA, candA, against, refFailures, candFailures, negRefFailures, negCandFailures, outside, buttonInk)
        rows.append([
            "meaning": meaning,
            "width": width,
            "height": height,
            "decision": decision,
            "delta": pack(against),
            "repeat": ["swiftui": pack(repeatRef), "appkit": pack(repeatCand)],
            "negative": [
                "id": negativeID(meaning),
                "swiftui": pack(negRefDelta),
                "appkit": pack(negCandDelta),
                "behaviorSeparated": negativeBehavior,
                "repeatSwiftui": pack(compare(negRef.image, try loadEngine(negB, "swiftui").image, crop)),
                "repeatAppkit": pack(compare(negCand.image, try loadEngine(negB, "appkit").image, crop)),
            ],
            "behavior": [
                "swiftui": refFailures,
                "appkit": candFailures,
                "negativeSwiftui": negRefFailures,
                "negativeAppkit": negCandFailures,
                "swiftuiSummary": summary(refA.behavior),
                "appkitSummary": summary(candA.behavior),
            ],
            "loss": loss,
            "cause": cause,
            "surface": [
                "swiftui": refA.surface,
                "appkit": candA.surface,
                "orientation": orientations,
                "crop": ["x": crop.minX, "y": crop.minY, "width": crop.width, "height": crop.height, "scale": scale],
            ],
            "outsideClip": outside,
            "buttonFrameInk": buttonInk,
        ])
        plates.append((meaning, width, "positive", refA.image, candA.image))
        plates.append((meaning, width, "negative", negRef.image, negCand.image))
    }
}

func negativeSeparated(_ meaning: String, _ positive: [String: Any], _ negative: [String: Any]) -> Bool {
    switch meaning {
    case "control.edit":
        return text(positive["value"]) != text(negative["value"]) || (positive["enabled"] as? Bool) != (negative["enabled"] as? Bool)
    case "control.action":
        return number(positive["clicks"]) != number(negative["clicks"])
    case "list.items":
        return list(positive["keys"]).map(text) != list(negative["keys"]).map(text)
    case "scroll.axis":
        return abs(number(positive["offsetY"]) - number(negative["offsetY"])) > 20
    case "navigation.destination":
        return text(positive["selection"]) != text(negative["selection"])
    default:
        return false
    }
}

func scrollOutside(_ ref: Loaded, _ cand: Loaded, _ negRef: Loaded, _ negCand: Loaded, _ item: [String: Any], _ scale: Double) -> [String: Any] {
    let frame = dict(dict(item["fixed"])["frame"])
    let x = Int(number(frame["x"]) + number(frame["width"]) / 2)
    let insideY = Int(number(frame["y"]) + number(frame["height"]) / 2)
    let outsideY = Int(number(frame["y"]) + number(frame["height"]) + 4)
    func sample(_ image: Bitmap, _ y: Int) -> [Int] {
        let px = Int((Double(x) * scale).rounded())
        let py = Int((Double(y) * scale).rounded())
        guard let pixel = image.at(px, py) else { return [] }
        return [Int(pixel.r), Int(pixel.g), Int(pixel.b)]
    }
    func white(_ rgb: [Int]) -> Bool { rgb.count == 3 && rgb.allSatisfy { $0 >= 250 } }
    let samples = [
        "swiftuiPositive": sample(ref.image, insideY),
        "appkitPositive": sample(cand.image, insideY),
        "swiftuiOutside": sample(ref.image, outsideY),
        "appkitOutside": sample(cand.image, outsideY),
        "swiftuiZero": sample(negRef.image, insideY),
        "appkitZero": sample(negCand.image, insideY),
    ]
    return [
        "samples": samples.mapValues { $0 },
        "outsideClear": white(samples["swiftuiOutside"]!) && white(samples["appkitOutside"]!),
    ]
}

func frameInk(_ image: Bitmap, _ item: [String: Any], _ scale: Double) -> Int {
    let frame = dict(dict(item["fixed"])["frame"])
    let rect = CGRect(x: number(frame["x"]) * scale, y: number(frame["y"]) * scale, width: number(frame["width"]) * scale, height: number(frame["height"]) * scale)
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var count = 0
    guard x1 > x0, y1 > y0 else { return 0 }
    for y in y0..<y1 {
        for x in x0..<x1 {
            let pixel = image.pixels[image.index(x, y)]
            if pixel.r < 250 || pixel.g < 250 || pixel.b < 250 { count += 1 }
        }
    }
    return count
}

func causeText(_ meaning: String, _ decision: String, _ ref: Loaded, _ cand: Loaded, _ against: DiffCount, _ refFailures: [String], _ candFailures: [String], _ negRef: [String], _ negCand: [String], _ outside: [String: Any], _ buttonInk: [String: Any]) -> String {
    let refSummary = summary(ref.behavior)
    let candSummary = summary(cand.behavior)
    switch meaning {
    case "scroll.axis":
        return "SwiftUI mechanism \(text(refSummary["mechanism"])). AppKit mechanism \(text(candSummary["mechanism"])). Observed offsets \(number(refSummary["offsetY"])) and \(number(candSummary["offsetY"])). Viewport samples \(refSummary["viewport"] ?? []) / \(candSummary["viewport"] ?? []). Outside the frame is \(outside["outsideClear"] as? Bool == true ? "clear" : "not clear"). Crop deltaOver20 is \(against.over20)."
    case "control.edit":
        return "SwiftUI value \(text(refSummary["value"])) focused \(refSummary["focused"] as? Bool == true). AppKit value \(text(candSummary["value"])) focused \(candSummary["focused"] as? Bool == true). Failed checks swiftui \(refFailures) appkit \(candFailures) negative \(negRef) \(negCand). Crop deltaOver20 is \(against.over20)."
    case "control.action":
        return "SwiftUI clicks \(number(refSummary["clicks"])) via \(text(refSummary["method"])). AppKit clicks \(number(candSummary["clicks"])) via \(text(candSummary["method"])). Opaque nonblank pixels inside the button frame: SwiftUI \(number(buttonInk["swiftui"])), AppKit \(number(buttonInk["appkit"])). Crop deltaOver20 is \(against.over20)."
    case "list.items":
        return "SwiftUI keys \(list(refSummary["keys"]).map(text).joined(separator: ",")). AppKit keys \(list(candSummary["keys"]).map(text).joined(separator: ",")). Reused views \(candSummary["reused"] ?? "n/a"). Crop deltaOver20 is \(against.over20)."
    case "navigation.destination":
        return "SwiftUI selection \(text(refSummary["selection"])) via \(text(refSummary["midway"])) then back, argument applied \(refSummary["argumentsApplied"] as? Bool == true), mark \(number(refSummary["mark"])). AppKit selection \(text(candSummary["selection"])), arguments applied \(candSummary["argumentsApplied"] as? Bool == true), mark \(number(candSummary["mark"])). History is absent on both. Crop deltaOver20 is \(against.over20)."
    default:
        return decision
    }
}

func cropImage(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 { for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) } }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

let groups = Dictionary(grouping: plates, by: { "\($0.0)-\($0.1)" })
for (key, group) in groups {
    let meaning = String(key.split(separator: "-").dropLast().joined(separator: "-"))
    let width = Int(key.split(separator: "-").last!) ?? 0
    let scale = group.first.map { Double($0.3.width) / Double(width) } ?? 1
    let crop = cropOf(meaning.isEmpty ? key : meaning, scale)
    let ordered = group.sorted { $0.2 > $1.2 }
    let cellW = max(1, Int(crop.width)), cellH = max(1, Int(crop.height))
    let label = 18, columns = 3
    let plateW = columns * cellW
    let plateH = ordered.count * (cellH + label)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in ordered.enumerated() {
        let top = rowIndex * (cellH + label) + label
        let images = [cropImage(row.3, crop), cropImage(row.4, crop)]
        for (column, image) in images.enumerated() {
            for y in 0..<image.height { for x in 0..<image.width { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) } }
        }
        let left = images[0], right = images[1]
        for y in 0..<min(left.height, right.height, cellH) {
            for x in 0..<min(left.width, right.width, cellW) {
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
    let attributes: [NSAttributedString.Key: Any] = [.font: NSFont.systemFont(ofSize: 12), .foregroundColor: NSColor.black]
    for (rowIndex, row) in ordered.enumerated() {
        let y = rowIndex * (cellH + label)
        for (column, title) in ["\(row.2) SwiftUI", "AppKit", "delta"].enumerated() {
            (title as NSString).draw(at: CGPoint(x: column * cellW + 4, y: y + 2), withAttributes: attributes)
        }
    }
    NSGraphicsContext.restoreGraphicsState()
    guard let image = context.makeImage() else { throw CocoaError(.fileWriteUnknown) }
    let url = output.appendingPathComponent("plate-\(key).png")
    guard let destination = CGImageDestinationCreateWithURL(url as CFURL, UTType.png.identifier as CFString, 1, nil) else { throw CocoaError(.fileWriteUnknown) }
    CGImageDestinationAddImage(destination, image, nil)
    if !CGImageDestinationFinalize(destination) { throw CocoaError(.fileWriteUnknown) }
}

var independence: [[String: Any]] = []
for viewport in document["viewports"] as! [[String: Any]] {
    let width = Int(number(viewport["width"]))
    guard let row = record("control.edit", "candidate-value", width, "a", independenceRenders),
          let positive = record("control.edit", "positive", width, "a", renders) else { continue }
    let ref = dict(row["swiftui"])
    let cand = dict(row["appkit"])
    let pos = dict(positive["swiftui"])
    independence.append([
        "width": width,
        "referenceValue": summary(dict(ref["behavior"]))["value"] as Any,
        "candidateValue": summary(dict(cand["behavior"]))["value"] as Any,
        "referenceSha256": text(ref["sha256"]),
        "candidateSha256": text(cand["sha256"]),
        "positiveReferenceSha256": text(pos["sha256"]),
        "referenceMatchesPositive": text(ref["sha256"]) == text(pos["sha256"]),
        "candidateDiffers": text(cand["sha256"]) != text(ref["sha256"]),
    ])
}

let results: [String: Any] = [
    "host": rendered["host"] as Any,
    "rows": rows,
    "independence": independence,
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": document["mismatch"] as Any,
        "measured-match": "behavior checks passed, repeat deltaOver20 is 0, the negative separated, and the crop deltaOver20 is 0",
        "measured-behavior": "behavior checks passed and the negative separated; crop pixels differ and the loss says why",
        "measured-mismatch": "a behavior check failed",
        "measured-unstable": "behavior passed but a repeat deltaOver20 is not 0",
        "negative-control-failed": "the changed field did not separate the captures",
        "capture-failed": "the crop was blank or the PNG did not match the probe anchor",
    ],
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
let counts = Dictionary(grouping: rows, by: { text($0["decision"]) }).mapValues(\.count)
print(counts.map { "\($0.key)=\($0.value)" }.sorted().joined(separator: " "))
