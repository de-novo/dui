import AppKit
import CryptoKit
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
struct Diff { var area = 0, over0 = 0, over20 = 0, maxDelta = 0 }

let arguments = CommandLine.arguments
if arguments.count != 3 { fputs("Usage: score IN OUT\n", stderr); exit(1) }
let source = URL(fileURLWithPath: arguments[1], isDirectory: true)
let output = URL(fileURLWithPath: arguments[2], isDirectory: true)
let document = try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("plan.json"))) as! [String: Any]
let renders = (try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any])["renders"] as! [[String: Any]]
let host = (try JSONSerialization.jsonObject(with: Data(contentsOf: source.appendingPathComponent("renders.json"))) as! [String: Any])["host"] as! [String: Any]
let environment = try String(contentsOf: source.appendingPathComponent("environment.txt"), encoding: .utf8)
let region = document["region"] as! [String: Any]
let regionRect = CGRect(x: number(region["x"]!), y: number(region["y"]!), width: number(region["width"]!), height: number(region["height"]!))
let cases = document["cases"] as! [[String: Any]]
let viewports = document["viewports"] as! [[String: Any]]

func number(_ value: Any) -> Double { (value as! NSNumber).doubleValue }
func text(_ value: Any?) -> String { value as? String ?? "" }
func dict(_ value: Any?) -> [String: Any] { value as? [String: Any] ?? [:] }
func list(_ value: Any?) -> [Any] { value as? [Any] ?? [] }
func strings(_ value: Any?) -> [String] { (value as? [String]) ?? [] }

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

func sha256Hex(_ url: URL) throws -> String {
    SHA256.hash(data: try Data(contentsOf: url)).map { String(format: "%02x", $0) }.joined()
}

func hex(_ text: String) -> RGBA {
    var value: UInt64 = 0
    Scanner(string: String(text.dropFirst())).scanHexInt64(&value)
    return RGBA(r: UInt8((value >> 16) & 0xff), g: UInt8((value >> 8) & 0xff), b: UInt8(value & 0xff), a: 255)
}

func hexOf(_ pixel: RGBA) -> String { String(format: "#%02x%02x%02x", pixel.r, pixel.g, pixel.b) }
func delta(_ a: RGBA, _ b: RGBA) -> Int { max(abs(Int(a.r) - Int(b.r)), abs(Int(a.g) - Int(b.g)), abs(Int(a.b) - Int(b.b))) }
func nonblank(_ image: Bitmap) -> Int { image.pixels.reduce(0) { $0 + (($1.r < 250 || $1.g < 250 || $1.b < 250) ? 1 : 0) } }

func compare(_ a: Bitmap, _ b: Bitmap, bounds: CGRect?) -> Diff {
    let width = min(a.width, b.width), height = min(a.height, b.height)
    var limit = CGRect(x: 0, y: 0, width: width, height: height)
    if let bounds { limit = limit.intersection(bounds) }
    var count = Diff()
    let x0 = Int(limit.minX), y0 = Int(limit.minY), x1 = Int(limit.maxX), y1 = Int(limit.maxY)
    count.area = max(0, x1 - x0) * max(0, y1 - y0)
    if a.width != b.width || a.height != b.height { count.maxDelta = 255; count.over0 = count.area; count.over20 = count.area; return count }
    for y in y0..<y1 {
        for x in x0..<x1 {
            let d = delta(a.pixels[a.index(x, y)], b.pixels[b.index(x, y)])
            if d > 0 { count.over0 += 1 }
            if d > 20 { count.over20 += 1 }
            if d > count.maxDelta { count.maxDelta = d }
        }
    }
    return count
}

func pack(_ count: Diff) -> [String: Any] { ["pixels": count.area, "deltaOver0": count.over0, "deltaOver20": count.over20, "maxDelta": count.maxDelta] }

func colorCount(_ image: Bitmap, _ color: RGBA) -> Int {
    image.pixels.reduce(0) { $0 + (delta($1, color) == 0 ? 1 : 0) }
}

func colorBounds(_ image: Bitmap, _ color: RGBA) -> [String: Any] {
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

func sampleHex(_ image: Bitmap, _ x: Int, _ y: Int) -> String {
    guard let pixel = image.at(x, y) else { return "out" }
    return hexOf(pixel)
}

func near(_ value: Any?, _ expected: Double) -> Bool {
    guard let number = value as? NSNumber else { return false }
    return abs(number.doubleValue - expected) < 0.01
}

func renderMeta(_ meaning: String, _ id: String, _ width: Int, _ pass: String) -> [String: Any] {
    renders.first { text($0["meaning"]) == meaning && text($0["id"]) == id && Int(number($0["width"]!)) == width && text($0["pass"]) == pass } ?? [:]
}

func swatchRect(_ fixed: [String: Any], _ index: Int) -> CGRect {
    let origin = dict(fixed["origin"])
    let swatch = dict(fixed["swatch"])
    let width = number(swatch["width"]!)
    let height = number(swatch["height"]!)
    let step = width + number(fixed["gap"]!)
    return CGRect(x: number(origin["x"]!) + Double(index) * step, y: number(origin["y"]!), width: width, height: height)
}

func center(_ rect: CGRect) -> (Int, Int) { (Int(rect.minX) + Int(rect.width) / 2, Int(rect.minY) + Int(rect.height) / 2) }

func inheritedHex(_ policy: String, _ inherited: String, _ initial: String) -> String {
    policy == "inherit" ? inherited : initial
}

func childWidth(_ unit: String, _ value: Double, _ parentWidth: Double) -> Double? {
    if unit == "multiplier" { return parentWidth * value }
    if unit == "pt" { return value }
    return nil
}

struct PlateRow { var title: String; var reference: Bitmap; var candidate: Bitmap }
var plates: [String: [PlateRow]] = [:]
var rows: [[String: Any]] = []
var failures: [String] = []
func check(_ name: String, _ pass: Bool, _ detail: String) {
    if !pass { failures.append("\(name): \(detail)") }
}

let brand = text(host["brand"])
check("host-arch", text(host["arch"]) == "arm64" && environment.contains("arch=arm64"), text(host["arch"]))
check("host-m1", brand.contains("Apple M1") && environment.contains("Apple M1"), brand)
check("host-scale", (host["renderScale"] as? Int) == 1 || near(host["renderScale"], 1), "scale")
check("host-window", (host["windowCreated"] as? Bool) == false, "window")
check("host-activation", text(host["activationPolicy"]) == "accessory" && (host["appActive"] as? Bool) == false, text(host["activationPolicy"]))
check("host-simulator", environment.contains("simulator=not-started"), "simulator")
check("host-boat", environment.contains("boat=not-used"), "boat")

for item in cases {
    let meaning = text(item["meaning"])
    let id = text(item["id"])
    let sourceValues = dict(dict(item["sourceDeclaration"])["values"])
    let planFields = dict(dict(item["plan"])["fields"])
    let fixed = dict(item["fixed"])
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        let height = Int(number(viewport["height"]!))
        let stem = "\(meaning)-\(id)-\(width)"
        let referenceA = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-a.png"))
        let referenceB = try loadPNG(source.appendingPathComponent("swiftui-\(stem)-b.png"))
        let candidateA = try loadPNG(source.appendingPathComponent("appkit-\(stem)-a.png"))
        let candidateB = try loadPNG(source.appendingPathComponent("appkit-\(stem)-b.png"))
        let repeatReference = compare(referenceA, referenceB, bounds: nil)
        let repeatCandidate = compare(candidateA, candidateB, bounds: nil)
        let full = compare(referenceA, candidateA, bounds: nil)
        let crop = compare(referenceA, candidateA, bounds: regionRect)
        let name = "\(meaning)/\(id)/\(width)"
        check("size-\(name)", referenceA.width == width && referenceA.height == height && candidateA.width == width && candidateA.height == height, "bitmap")
        check("repeat-swift-\(name)", repeatReference.over0 == 0, "delta \(repeatReference.over0)")
        check("repeat-appkit-\(name)", repeatCandidate.over0 == 0, "delta \(repeatCandidate.over0)")
        check("nonblank-\(name)", nonblank(referenceA) > 0 && nonblank(candidateA) > 0 && nonblank(referenceA) == nonblank(referenceB) && nonblank(candidateA) == nonblank(candidateB), "blank")
        check("full-crop-\(name)", full.over20 == crop.over20 && full.over0 == crop.over0, "full \(full.over20) crop \(crop.over20)")
        let record = renderMeta(meaning, id, width, "a")
        let swift = dict(record["swiftui"])
        let appkit = dict(record["appkit"])
        check("window-\(name)", (appkit["windowCreated"] as? Bool) == false && (record["referenceInput"] as? String) == "sourceDeclaration.values" && (record["candidateInput"] as? String) == "plan.fields", "inputs")
        var swiftSamples: [String: String] = [:]
        var appkitSamples: [String: String] = [:]
        if meaning == "style.default" {
            try checkStyle(item: item, name: name, reference: referenceA, candidate: candidateA, swift: swift, appkit: appkit, swiftSamples: &swiftSamples, appkitSamples: &appkitSamples)
        } else {
            try checkLength(item: item, name: name, reference: referenceA, candidate: candidateA, swift: swift, appkit: appkit, swiftSamples: &swiftSamples, appkitSamples: &appkitSamples)
        }
        let verdict: String
        if text(item["role"]) == "plan-only" {
            verdict = full.over20 > repeatReference.over20 ? "plan-only-diverged" : "plan-only-failed"
        } else if text(item["role"]) == "unresolved" {
            verdict = full.over20 <= repeatReference.over20 ? "unresolved-diagnostic" : "unresolved-disagreed"
        } else {
            verdict = full.over20 <= repeatReference.over20 ? "measured-match" : "measured-mismatch"
        }
        check("verdict-\(name)", verdict == "measured-match" || verdict == "plan-only-diverged" || verdict == "unresolved-diagnostic", verdict)
        rows.append([
            "meaning": meaning,
            "id": id,
            "role": text(item["role"]),
            "width": width,
            "height": height,
            "verdict": verdict,
            "swiftuiNonblank": nonblank(referenceA),
            "appkitNonblank": nonblank(candidateA),
            "referenceRepeat": pack(repeatReference),
            "candidateRepeat": pack(repeatCandidate),
            "against": ["full": pack(full), "crop": pack(crop)],
            "samples": ["swiftui": box(swiftSamples), "appkit": box(appkitSamples)],
            "swiftuiSha256": try sha256Hex(source.appendingPathComponent("swiftui-\(stem)-a.png")),
            "appkitSha256": try sha256Hex(source.appendingPathComponent("appkit-\(stem)-a.png")),
            "sourcePolicyOrUnit": sourceValues["policy"] ?? sourceValues["unit"] as Any,
            "planPolicyOrUnit": planFields["policy"] ?? planFields["unit"] as Any,
        ])
        let key = "\(meaning)-\(width)"
        plates[key, default: []].append(PlateRow(title: "\(meaning) \(id)", reference: cropped(referenceA, regionRect), candidate: cropped(candidateA, regionRect)))
        _ = fixed
    }
}

for item in cases where text(item["role"]) == "plan-only" {
    let meaning = text(item["meaning"])
    let held = text(item["heldSource"])
    for viewport in viewports {
        let width = Int(number(viewport["width"]!))
        for pass in ["a", "b"] {
            let oracle = try sha256Hex(source.appendingPathComponent("swiftui-\(meaning)-\(text(item["id"]))-\(width)-\(pass).png"))
            let heldHash = try sha256Hex(source.appendingPathComponent("swiftui-\(meaning)-\(held)-\(width)-\(pass).png"))
            let candidate = try sha256Hex(source.appendingPathComponent("appkit-\(meaning)-\(text(item["id"]))-\(width)-\(pass).png"))
            let heldCandidate = try sha256Hex(source.appendingPathComponent("appkit-\(meaning)-\(held)-\(width)-\(pass).png"))
            check("plan-only-oracle-\(meaning)/\(width)/\(pass)", oracle == heldHash, "swiftui moved")
            check("plan-only-candidate-\(meaning)/\(width)/\(pass)", candidate != heldCandidate, "appkit stayed")
        }
    }
}

for width in viewports.map({ Int(number($0["width"]!)) }) {
    let navy = row(meaning: "style.default", id: "inherit-navy", width: width)
    let mark = row(meaning: "style.default", id: "inherit-mark", width: width)
    check("parent-change-inherited-\(width)", sample(navy, "swiftui", "inherited") != sample(mark, "swiftui", "inherited") && sample(navy, "appkit", "inherited") != sample(mark, "appkit", "inherited"), "inherited did not follow the parent")
    check("parent-change-sibling-\(width)", sample(navy, "swiftui", "sibling") == sample(mark, "swiftui", "sibling") && sample(navy, "appkit", "sibling") == sample(mark, "appkit", "sibling"), "sibling moved")
    check("parent-change-nested-\(width)", sample(navy, "swiftui", "nested") == sample(mark, "swiftui", "nested") && sample(navy, "appkit", "nested") == sample(mark, "appkit", "nested"), "nested moved")
    let narrow = row(meaning: "length.resolve", id: "multiplier-w200", width: width)
    let wide = row(meaning: "length.resolve", id: "multiplier-w280", width: width)
    let pointsNarrow = row(meaning: "length.resolve", id: "points-w200", width: width)
    let pointsWide = row(meaning: "length.resolve", id: "points-w280", width: width)
    check("width-varies-\(width)", sample(narrow, "swiftui", "marker") != sample(wide, "swiftui", "marker") && sample(narrow, "appkit", "marker") != sample(wide, "appkit", "marker"), "parent width did not change the multiplier child")
    check("width-constant-\(width)", sample(pointsNarrow, "swiftui", "child") == sample(pointsWide, "swiftui", "child") && sample(pointsNarrow, "swiftui", "past") == "#e7e1d6" && sample(pointsWide, "swiftui", "past") == "#e7e1d6" && sample(pointsNarrow, "appkit", "past") == "#e7e1d6" && sample(pointsWide, "appkit", "past") == "#e7e1d6", "pt width followed the parent")
    let unresolved = row(meaning: "length.resolve", id: "unresolved-percent", width: width)
    check("percent-not-multiplier-\(width)", sample(unresolved, "swiftui", "child") == "#e7e1d6" && sample(unresolved, "appkit", "child") == "#e7e1d6" && sample(narrow, "swiftui", "child") == "#1f4e79", "percent drew a child")
}

let widths = viewports.map { Int(number($0["width"]!)) }
for id in ["inherit-navy", "inherit-mark", "initial", "plan-only"] {
    check("viewport-style-\(id)", sample(row(meaning: "style.default", id: id, width: widths[0]), "swiftui", "inherited") == sample(row(meaning: "style.default", id: id, width: widths[1]), "swiftui", "inherited") && sample(row(meaning: "style.default", id: id, width: widths[0]), "appkit", "inherited") == sample(row(meaning: "style.default", id: id, width: widths[1]), "appkit", "inherited"), "viewport changed style")
}
for id in ["multiplier-w200", "multiplier-w280", "points-w200", "points-w280", "unresolved-percent", "plan-only"] {
    let left = row(meaning: "length.resolve", id: id, width: widths[0])
    let right = row(meaning: "length.resolve", id: id, width: widths[1])
    check("viewport-length-\(id)", sample(left, "swiftui", "child") == sample(right, "swiftui", "child") && sample(left, "appkit", "child") == sample(right, "appkit", "child") && sample(left, "swiftui", "marker") == sample(right, "swiftui", "marker") && (left["swiftuiNonblank"] as! Int) == (right["swiftuiNonblank"] as! Int), "viewport changed length")
}

func box(_ samples: [String: String]) -> [String: Any] {
    var out: [String: Any] = [:]
    for (key, value) in samples { out[key] = value }
    return out
}
func row(meaning: String, id: String, width: Int) -> [String: Any] {
    rows.first { text($0["meaning"]) == meaning && text($0["id"]) == id && ($0["width"] as! Int) == width } ?? [:]
}
func sample(_ row: [String: Any], _ engine: String, _ name: String) -> String {
    text(dict(dict(row["samples"])[engine])[name])
}

func checkStyle(item: [String: Any], name: String, reference: Bitmap, candidate: Bitmap, swift: [String: Any], appkit: [String: Any], swiftSamples: inout [String: String], appkitSamples: inout [String: String]) throws {
    let sourceValues = dict(dict(item["sourceDeclaration"])["values"])
    let planFields = dict(dict(item["plan"])["fields"])
    let fixed = dict(item["fixed"])
    let initial = text(fixed["initialInk"])
    let sibling = text(fixed["explicitSibling"])
    let nested = text(fixed["nestedOverride"])
    let swiftInherited = inheritedHex(text(sourceValues["policy"]), text(sourceValues["inheritedValue"]), initial)
    let appkitInherited = inheritedHex(text(planFields["policy"]), text(planFields["inheritedValue"]), initial)
    let names = ["inherited", "sibling", "nested"]
    let expectedSwift = [swiftInherited, sibling, nested]
    let expectedAppkit = [appkitInherited, sibling, nested]
    for index in 0..<3 {
        let rect = swatchRect(fixed, index)
        let point = center(rect)
        let left = sampleHex(reference, point.0, point.1)
        let right = sampleHex(candidate, point.0, point.1)
        swiftSamples[names[index]] = left
        appkitSamples[names[index]] = right
        check("sample-swift-\(names[index])-\(name)", left == expectedSwift[index], "\(left) != \(expectedSwift[index])")
        check("sample-appkit-\(names[index])-\(name)", right == expectedAppkit[index], "\(right) != \(expectedAppkit[index])")
        let area = Int(rect.width * rect.height)
        check("count-swift-\(names[index])-\(name)", colorCount(reference, hex(expectedSwift[index])) == area, "count")
        check("count-appkit-\(names[index])-\(name)", colorCount(candidate, hex(expectedAppkit[index])) == area, "count")
        check("rect-\(names[index])-\(name)", sameRect(colorBounds(reference, hex(expectedSwift[index])), rect) && sameRect(colorBounds(candidate, hex(expectedAppkit[index])), rect), "bounds")
    }
    let outside = sampleHex(reference, 34, 50)
    check("outside-\(name)", outside == "#ffffff" && sampleHex(candidate, 34, 50) == "#ffffff", outside)
    check("nonblank-style-\(name)", nonblank(reference) == 2160 && nonblank(candidate) == 2160, "\(nonblank(reference)) \(nonblank(candidate))")
    let reads = dict(swift["reads"])
    check("environment-\(name)", text(reads["inherited"]) == "ProbeInkKey" && text(reads["sibling"]) == "ProbeInkKey" && text(reads["nested-child"]) == "ProbeInkKey", "reads")
    check("supplied-\(name)", (swift["suppliedParent"] as? Bool) == (text(sourceValues["policy"]) == "inherit"), "supplied")
    let walks = list(appkit["walks"]).map { dict($0) }
    func found(_ id: String) -> [String: Any] { walks.first { text($0["id"]) == id } ?? [:] }
    let inheritedWalk = found("inherited")
    let siblingWalk = found("sibling")
    let nestedWalk = found("nested-child")
    check("leaf-inherited-\(name)", text(inheritedWalk["leafDeclaredFrom"]) == "none", text(inheritedWalk["leafDeclaredFrom"]))
    check("leaf-sibling-\(name)", text(siblingWalk["leafDeclaredFrom"]) == "fixed.explicitSibling" && strings(siblingWalk["chain"]) == ["sibling"], text(siblingWalk["supplier"]))
    check("leaf-nested-\(name)", text(nestedWalk["leafDeclaredFrom"]) == "none" && strings(nestedWalk["chain"]) == ["nested-child", "nested"] && text(nestedWalk["supplierDeclaredFrom"]) == "fixed.nestedOverride", strings(nestedWalk["chain"]).joined(separator: ">"))
    if text(planFields["policy"]) == "inherit" {
        check("walk-inherit-\(name)", strings(inheritedWalk["chain"]) == ["inherited", "parent"] && text(inheritedWalk["supplier"]) == "parent" && text(inheritedWalk["supplierDeclaredFrom"]) == "plan.fields.inheritedValue" && text(inheritedWalk["color"]) == text(planFields["inheritedValue"]), strings(inheritedWalk["chain"]).joined(separator: ">"))
    } else {
        check("walk-initial-\(name)", strings(inheritedWalk["chain"]) == ["inherited", "parent", "viewport", "initial"] && text(inheritedWalk["supplier"]) == "initial" && text(inheritedWalk["color"]) == initial && text(inheritedWalk["color"]) != text(planFields["inheritedValue"]), strings(inheritedWalk["chain"]).joined(separator: ">"))
    }
    check("appearance-\(name)", (appkit["appearanceCarrier"] as? Bool) == false && text(appkit["backend"]) == "owned-view-walk", text(appkit["backend"]))
}

func checkLength(item: [String: Any], name: String, reference: Bitmap, candidate: Bitmap, swift: [String: Any], appkit: [String: Any], swiftSamples: inout [String: String], appkitSamples: inout [String: String]) throws {
    let sourceValues = dict(dict(item["sourceDeclaration"])["values"])
    let planFields = dict(dict(item["plan"])["fields"])
    let fixed = dict(item["fixed"])
    let parent = dict(fixed["parent"])
    let child = dict(fixed["child"])
    let parentWidth = number(parent["width"]!)
    let parentHeight = number(parent["height"]!)
    let childHeight = number(child["height"]!)
    let originX = Int(number(parent["x"]!))
    let originY = Int(number(parent["y"]!))
    let paper = text(parent["color"])
    let ink = text(child["color"])
    let swiftWidth = childWidth(text(sourceValues["unit"]), number(sourceValues["value"]!), parentWidth)
    let appkitWidth = childWidth(text(planFields["unit"]), number(planFields["value"]!), parentWidth)
    func paint(_ image: Bitmap, _ width: Double?, _ samples: inout [String: String]) {
        samples["child"] = sampleHex(image, originX + 4, originY + 4)
        samples["marker"] = sampleHex(image, 130, originY + 4)
        samples["below"] = sampleHex(image, originX + 4, originY + Int(childHeight) + 4)
        samples["outside"] = sampleHex(image, originX + 4, originY + Int(parentHeight) + 4)
        if let width {
            samples["past"] = sampleHex(image, originX + Int(width), originY + 4)
            samples["last"] = sampleHex(image, originX + Int(width) - 1, originY + 4)
        } else {
            samples["past"] = samples["child"] ?? ""
            samples["last"] = samples["child"] ?? ""
        }
    }
    paint(reference, swiftWidth, &swiftSamples)
    paint(candidate, appkitWidth, &appkitSamples)
    func expect(_ engine: String, _ width: Double?, _ image: Bitmap, _ samples: [String: String]) {
        let area = Int(parentWidth * parentHeight)
        if let width {
            let inkArea = Int(width * childHeight)
            check("\(engine)-child-\(name)", samples["child"] == ink && samples["last"] == ink && samples["past"] == paper && samples["below"] == paper, "\(samples)")
            check("\(engine)-count-\(name)", colorCount(image, hex(ink)) == inkArea && colorCount(image, hex(paper)) == area - inkArea, "ink \(colorCount(image, hex(ink)))")
            check("\(engine)-rect-\(name)", sameRect(colorBounds(image, hex(ink)), CGRect(x: Double(originX), y: Double(originY), width: width, height: childHeight)), "bounds")
        } else {
            check("\(engine)-unresolved-\(name)", samples["child"] == paper && colorCount(image, hex(ink)) == 0 && colorCount(image, hex(paper)) == area, samples["child"] ?? "")
        }
        check("\(engine)-outside-\(name)", samples["outside"] == "#ffffff", samples["outside"] ?? "")
        check("\(engine)-nonblank-\(name)", nonblank(image) == area, "\(nonblank(image))")
    }
    expect("swiftui", swiftWidth, reference, swiftSamples)
    expect("appkit", appkitWidth, candidate, appkitSamples)
    if text(sourceValues["unit"]) == "multiplier" {
        check("swift-proposal-\(name)", text(swift["probe"]) == "GeometryReader" && near(swift["proposed"], parentWidth) && near(swift["resolved"], parentWidth * number(sourceValues["value"]!)), "proposed \(swift["proposed"] ?? "")")
    } else if text(sourceValues["unit"]) == "pt" {
        check("swift-points-\(name)", text(swift["probe"]) == "frame-points" && text(swift["proposed"]) == "not-read" && near(swift["resolved"], number(sourceValues["value"]!)), text(swift["probe"]))
    } else {
        check("swift-unresolved-\(name)", text(swift["probe"]) == "unresolved" && text(swift["proposed"]) == "not-read" && text(swift["resolved"]) == "not-drawn", text(swift["probe"]))
    }
    check("formula-\(name)", appkit["formulaWidth"] is NSNull, "formula")
    if text(planFields["unit"]) == "multiplier" && text(planFields["reference"]) == "parent.widthAnchor" {
        check("constraint-multiplier-\(name)", text(appkit["expression"]) == "widthAnchor.constraint(equalTo: parent.widthAnchor, multiplier:)" && (appkit["multiplierUsed"] as? Bool) == true && (appkit["secondItemIsParent"] as? Bool) == true && near(appkit["constraintMultiplier"], number(planFields["value"]!)) && near(appkit["measuredWidth"], parentWidth * number(planFields["value"]!)), text(appkit["expression"]))
    } else if text(planFields["unit"]) == "pt" {
        check("constraint-constant-\(name)", text(appkit["expression"]) == "widthAnchor.constraint(equalToConstant:)" && (appkit["multiplierUsed"] as? Bool) == false && (appkit["secondItemIsParent"] as? Bool) == false && near(appkit["constraintConstant"], number(planFields["value"]!)) && near(appkit["measuredWidth"], number(planFields["value"]!)), text(appkit["expression"]))
    } else {
        let diagnostic = dict(appkit["diagnostic"])
        let location = dict(diagnostic["location"])
        check("diagnostic-\(name)", text(appkit["expression"]) == "unresolved" && text(diagnostic["code"]) == "unresolved-length" && text(location["fixture"]) == text(item["id"]) && text(location["file"]).contains("macos-context/plan.mjs") && number(location["line"]!) > 0 && appkit["measuredWidth"] is NSNull, text(diagnostic["code"]))
    }
    if text(item["id"]) == "plan-only" {
        check("plan-only-reference-unused-\(name)", text(planFields["reference"]) == "parent.widthAnchor" && text(planFields["unit"]) == "pt" && (appkit["secondItemIsParent"] as? Bool) == false, text(planFields["reference"]))
    }
}

func sameRect(_ bounds: [String: Any], _ rect: CGRect) -> Bool {
    let found = dict(bounds["rect"])
    if found.isEmpty { return false }
    return Int(number(found["x"]!)) == Int(rect.minX) && Int(number(found["y"]!)) == Int(rect.minY) && Int(number(found["width"]!)) == Int(rect.width) && Int(number(found["height"]!)) == Int(rect.height)
}

func cropped(_ image: Bitmap, _ rect: CGRect) -> Bitmap {
    let x0 = max(0, Int(rect.minX)), y0 = max(0, Int(rect.minY))
    let x1 = min(image.width, Int(rect.maxX)), y1 = min(image.height, Int(rect.maxY))
    var pixels: [RGBA] = []
    for y in y0..<y1 { for x in x0..<x1 { pixels.append(image.pixels[image.index(x, y)]) } }
    return Bitmap(width: max(0, x1 - x0), height: max(0, y1 - y0), pixels: pixels)
}

for (key, group) in plates {
    let cellW = Int(regionRect.width), cellH = Int(regionRect.height), label = 16, columns = 3
    let plateW = columns * cellW
    let plateH = group.count * (cellH + label)
    var pixels = [RGBA](repeating: RGBA(r: 255, g: 255, b: 255, a: 255), count: plateW * plateH)
    func put(_ x: Int, _ y: Int, _ pixel: RGBA) {
        guard x >= 0, y >= 0, x < plateW, y < plateH else { return }
        pixels[y * plateW + x] = pixel
    }
    for (rowIndex, row) in group.enumerated() {
        let top = rowIndex * (cellH + label) + label
        for (column, image) in [row.reference, row.candidate].enumerated() {
            for y in 0..<image.height { for x in 0..<image.width { put(column * cellW + x, top + y, image.pixels[image.index(x, y)]) } }
        }
        let left = row.reference, right = row.candidate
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
    for (rowIndex, row) in group.enumerated() {
        let y = CGFloat(rowIndex * (cellH + label))
        for (column, title) in ["\(row.title) SwiftUI", "AppKit", "delta"].enumerated() {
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

let counts = Dictionary(grouping: rows, by: { text($0["verdict"]) }).mapValues(\.count)
let results: [String: Any] = [
    "scope": document["scope"] as Any,
    "columns": document["columns"] as Any,
    "environment": environment,
    "host": host,
    "definition": [
        "mismatch": "max absolute RGB channel difference",
        "over20": document["mismatch"] as Any,
        "nonblank": document["nonblank"] as Any,
        "crop": region,
        "measured-match": "delta>20 does not exceed the SwiftUI repeat",
        "plan-only-diverged": "sourceDeclaration bitmap matches the held source and plan.fields bitmap does not",
        "unresolved-diagnostic": "percent input draws no child on either side and keeps its source location",
        "lengthRule": document["lengthRule"] as Any,
    ],
    "counts": counts,
    "failures": failures,
    "rows": rows,
]
try JSONSerialization.data(withJSONObject: results, options: [.prettyPrinted, .sortedKeys]).write(to: output.appendingPathComponent("results.json"))
if failures.isEmpty {
    print(counts.map { "\($0.key)=\($0.value)" }.sorted().joined(separator: " "))
} else {
    for failure in failures.prefix(40) { fputs(failure + "\n", stderr) }
    fputs("failures \(failures.count)\n", stderr)
    exit(1)
}
